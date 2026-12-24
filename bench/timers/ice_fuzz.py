#!/usr/bin/env python3
"""Clock (a): the internal-compiler-error fuzzer (bench/timers, docs/PRODUCTION.md Section 14).

Feeds random and mutated source text to the frozen `drics check`, `drics fmt` and `drics run`
and flags as an internal error (ICE):
  * a panic (exit 101, or "panicked at" on stderr), or text that says "this is a bug in Drics";
  * death by a signal (SIGSEGV, SIGABRT from a stack overflow, ...);
  * a timeout of `check` or `fmt` (they must always end);
  * running out of memory in `check` or `fmt` (the unit's MemoryMax, or --mem-mb of address space).
A timeout or out-of-memory of `run` is recorded but not an ICE, because a mutated program may
loop or allocate forever by itself.

Programs run with `--allow Io` (no files, network, environment), stdin from /dev/null, in a
scratch directory under target/. Reproductions go to bench/timers/repro/ice/.

Run it with `python3 -I bench/timers/ice_fuzz.py` (fuzz.sh ice does).
"""

import hashlib
import json
import os
import random
import resource
import signal
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def arg(name, default):
    if name in sys.argv:
        return sys.argv[sys.argv.index(name) + 1]
    return default


BIN = arg("--bin", None)
STATE = os.path.join(HERE, "state", "ice.json")
LOG = os.path.join(HERE, "logs", "ice.log")
REPRO = os.path.join(HERE, "repro", "ice")
WORK = os.path.join(ROOT, "target", "timers", "ice-work")
# Address-space limit per child. The interpreter reserves a 2 GiB stack (src/interp.rs,
# STACK_BYTES) that it mostly never touches, so this is virtual; the real cap on memory is the
# systemd unit's MemoryMax (fuzz.sh), whose OOM kill shows here as SIGKILL.
MEM_MB = int(arg("--mem-mb", "3072"))
TIMEOUT = float(arg("--timeout", "10"))
SAVE_PER_SIG = 5

KEYWORDS = (
    "fn let mut if else while for in match return break continue type enum import pub uses "
    "test expect requires ensures result true false not and or with Some None Ok Err Map "
    "List Heap Set Int Str Bool Float Unit BigInt Option Result Fn print len push pop"
).split()
PUNCT = list("{}()[]<>,.:;=+-*/%!?&|\"'`$\\#@^~") + [
    "->", "=>", "==", "!=", "<=", ">=", "+=", "-=", "${", "::", "..", "//", "/*", "*/",
    "\n", "\n    ", "    ", "\t", "\r\n", "\u00e9", "\u200b", "\U0001f600", "\x00",
    "9223372036854775807", "9223372036854775808", "-9223372036854775808", "1e308", "0.0",
    "\"\\u{110000}\"", "\"${", "'", "x" * 300,
]


def log(msg):
    line = time.strftime("%Y-%m-%d %H:%M:%S") + " " + msg
    with open(LOG, "a") as f:
        f.write(line + "\n")


def load_corpus():
    seen, corpus = set(), []
    skip = ("target", ".lake", "node_modules", "timers")
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in skip and not d.startswith(".")]
        for name in files:
            if not name.endswith(".drc"):
                continue
            try:
                with open(os.path.join(base, name), encoding="utf-8", errors="replace") as f:
                    text = f.read()
            except OSError:
                continue
            h = hashlib.sha256(text.encode()).digest()
            if h not in seen and 0 < len(text) < 200_000:
                seen.add(h)
                corpus.append(text)
    return corpus


def tokens(text):
    out, cur = [], ""
    for ch in text:
        if ch.isalnum() or ch == "_":
            cur += ch
        else:
            if cur:
                out.append(cur)
                cur = ""
            out.append(ch)
    if cur:
        out.append(cur)
    return out


def random_soup(rng):
    n = rng.randint(1, 400)
    parts = []
    for _ in range(n):
        r = rng.random()
        if r < 0.45:
            parts.append(rng.choice(KEYWORDS))
        elif r < 0.85:
            parts.append(rng.choice(PUNCT))
        else:
            parts.append(str(rng.randint(-10**6, 10**6)))
        parts.append(" " if rng.random() < 0.7 else "")
    return "".join(parts)


def deep_nest(rng):
    depth = rng.choice([50, 200, 1000, 5000, 20000])
    kind = rng.randrange(4)
    if kind == 0:
        body = "(" * depth + "1" + ")" * depth
    elif kind == 1:
        body = "[" * depth + "]" * depth
    elif kind == 2:
        body = "1" + " + 1" * depth
    else:
        body = "if true { " * depth + "1" + " } else { 0 }" * depth
    return "fn main() uses Io {\n    let x = " + body + "\n    print(\"${x}\")\n}\n"


def mutate(rng, text, corpus):
    toks = tokens(text)
    for _ in range(rng.randint(1, 8)):
        if not toks:
            toks = tokens(rng.choice(corpus))
        op = rng.randrange(9)
        i = rng.randrange(len(toks)) if toks else 0
        if op == 0:
            del toks[i : i + rng.randint(1, 5)]
        elif op == 1:
            toks[i:i] = toks[i : i + rng.randint(1, 20)]
        elif op == 2:
            toks[i] = rng.choice(KEYWORDS + PUNCT)
        elif op == 3:
            toks.insert(i, rng.choice(KEYWORDS + PUNCT))
        elif op == 4:
            j = rng.randrange(len(toks))
            toks[i], toks[j] = toks[j], toks[i]
        elif op == 5:
            other = tokens(rng.choice(corpus))
            if other:
                a = rng.randrange(len(other))
                toks[i:i] = other[a : a + rng.randint(1, 60)]
        elif op == 6:
            del toks[i:]
        elif op == 7:
            if toks[i].isdigit():
                toks[i] = rng.choice(["0", "-1", "9223372036854775807", "99999999999999999999"])
        else:
            lines = "".join(toks).split("\n")
            if len(lines) > 2:
                a = rng.randrange(len(lines))
                b = rng.randrange(len(lines))
                lines[a], lines[b] = lines[b], lines[a]
            toks = tokens("\n".join(lines))
    out = "".join(toks)
    if rng.random() < 0.05:
        b = bytearray(out.encode("utf-8", "replace"))
        for _ in range(rng.randint(1, 4)):
            if b:
                b[rng.randrange(len(b))] = rng.randrange(256)
        out = b.decode("utf-8", "replace") if rng.random() < 0.5 else b.decode("latin-1")
    return out


def limits():
    os.nice(0)
    lim = MEM_MB * 1024 * 1024
    resource.setrlimit(resource.RLIMIT_AS, (lim, lim))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (64 << 20, 64 << 20))
    os.setsid()


def run(cmd, cwd):
    try:
        p = subprocess.Popen(
            cmd, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, preexec_fn=limits, env={"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8"},
        )
    except OSError as e:
        return ("spawn", str(e), b"")
    try:
        out, err = p.communicate(timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        out, err = p.communicate()
        return ("timeout", None, err)
    return ("exit", p.returncode, err)


def classify(sub, kind, rc, err):
    """None when fine; else (is_ice, signature)."""
    text = err.decode("utf-8", "replace")
    oom = "memory allocation of" in text or "capacity overflow" in text
    if kind == "timeout":
        return (sub != "run", f"{sub}:timeout")
    if kind == "spawn":
        return (True, f"{sub}:spawn")
    if "panicked at" in text:
        where = text.split("panicked at", 1)[1].split("\n", 1)[0].strip()
        return (True, f"{sub}:panic:{where[:160]}")
    if "this is a bug in Drics" in text:
        return (True, f"{sub}:bug-text")
    if rc == 101:
        return (True, f"{sub}:exit101")
    if rc < 0:
        if oom or rc == -signal.SIGKILL:
            return (sub != "run", f"{sub}:oom")
        sig = signal.Signals(-rc).name if -rc in signal.Signals._value2member_map_ else str(-rc)
        return (True, f"{sub}:signal:{sig}")
    if oom:
        return (sub != "run", f"{sub}:oom")
    return None


def main():
    if not BIN or not os.path.isfile(BIN):
        sys.exit("usage: ice_fuzz.py --bin FROZEN_DRICS")
    os.makedirs(REPRO, exist_ok=True)
    os.makedirs(WORK, exist_ok=True)
    st = {"iter": 0, "execs": 0, "ices": 0, "notes": 0, "active_seconds": 0.0, "sigs": {},
          "started": time.strftime("%Y-%m-%dT%H:%M:%S%z")}
    if os.path.exists(STATE):
        with open(STATE) as f:
            st.update(json.load(f))
    corpus = load_corpus()
    log(f"start: binary {BIN}, corpus {len(corpus)} files, resuming at iteration {st['iter']}, "
        f"{st['active_seconds'] / 3600:.2f} h done, mem limit {MEM_MB} MiB, timeout {TIMEOUT} s")
    last_save = last_log = time.time()
    t_prev = time.time()
    src = os.path.join(WORK, "fuzz.drc")
    while True:
        rng = random.Random(st["iter"] * 2654435761 + 17)
        r = rng.random()
        if r < 0.80:
            text = mutate(rng, rng.choice(corpus), corpus)
        elif r < 0.95:
            text = random_soup(rng)
        else:
            text = deep_nest(rng)
        subs = ["check", "fmt", "run"]
        for sub in subs:
            with open(src, "w", encoding="utf-8", errors="replace") as f:
                f.write(text)
            if sub == "check":
                cmd = [BIN, "check", src, "--json"] if rng.random() < 0.3 else [BIN, "check", src]
            elif sub == "fmt":
                cmd = [BIN, "fmt", src]
            else:
                cmd = [BIN, "run", src, "--allow", "Io"]
            kind, rc, err = run(cmd, WORK)
            st["execs"] += 1
            res = classify(sub, kind, rc, err)
            if res is None:
                continue
            is_ice, sig = res
            n = st["sigs"].get(sig, 0) + 1
            st["sigs"][sig] = n
            if is_ice:
                st["ices"] += 1
            else:
                st["notes"] += 1
            if n <= SAVE_PER_SIG:
                tag = "ice" if is_ice else "note"
                name = f"{tag}-{st['iter']}-{sub}"
                with open(os.path.join(REPRO, name + ".drc"), "w", encoding="utf-8", errors="replace") as f:
                    f.write(text)
                with open(os.path.join(REPRO, name + ".json"), "w") as f:
                    json.dump({"iter": st["iter"], "cmd": [os.path.basename(c) if c == src else c for c in cmd],
                               "outcome": kind, "rc": rc, "signature": sig,
                               "stderr_tail": err.decode("utf-8", "replace")[-4000:]}, f, indent=2)
                log(f"{'ICE' if is_ice else 'note'} iteration {st['iter']} {sig} -> repro/ice/{name}.drc")
            if sub == "check" and kind == "timeout":
                break
        st["iter"] += 1
        now = time.time()
        st["active_seconds"] += now - t_prev
        t_prev = now
        if now - last_save > 30:
            tmp = STATE + ".tmp"
            with open(tmp, "w") as f:
                json.dump(st, f, indent=1)
            os.replace(tmp, STATE)
            last_save = now
        if now - last_log > 600:
            log(f"progress: {st['iter']} inputs, {st['execs']} runs, {st['active_seconds'] / 3600:.2f} h, "
                f"{st['ices']} ICEs, {st['notes']} notes, {len(st['sigs'])} signatures")
            last_log = now


if __name__ == "__main__":
    main()
