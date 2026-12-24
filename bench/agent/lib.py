"""Shared code of the agent benchmark: workspaces, graders and policy checks.

Standard library only. Agent-written code is only ever run through the wrappers in bin/, which
use bwrap to remove the network and make everything but the scratch folder read-only.
"""

from __future__ import annotations

import ast
import hashlib
import importlib.util
import json
import os
import re
import shutil
import subprocess
import tempfile

AGENT = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(AGENT))
BASE = os.path.join(AGENT, "base")
TASKS = os.path.join(AGENT, "tasks")
DRICS = os.path.join(AGENT, "bin", "drics-path", "drics")          # wrapper around drics-0.7
PYTHON = os.path.join(AGENT, "bin", "python-path", "python3")      # wrapper around /usr/bin/python3
HARNESS = os.path.join(AGENT, "py_harness.py")
WORK = os.path.join(ROOT, "target", "agentbench")
GRADE_TMP = os.path.join(WORK, "_grade")
TIMEOUT = 60
LANGS = ("drics", "python")

# ---------------------------------------------------------------- the rules of the codebase

PURE_SECTIONS = ("catalog", "inventory", "orders", "pricing", "discounts", "checkout", "report")
PURE_DRICS = ["default_config", "parse_setting", "config_from", "data_lines", "fields", "parse_catalog",
              "find_product", "parse_stock", "reserve", "low_stock", "parse_item", "split_list",
              "parse_orders", "price_line", "subtotal", "tax", "valid_discount", "valid_lines",
              "discount_for", "discount_amount", "total_discount", "place_order", "process_orders",
              "receipt_event", "reject_event", "batch_events", "money", "units_sold", "render_report"]
PURE_PY_MODULES = ("csvtext", "catalog", "inventory", "orders", "pricing", "discounts", "checkout", "report")
PURE_PY_NAMES = {"config": {"default_config", "parse_setting", "config_from"},
                 "audit": {"receipt_event", "reject_event", "batch_events"}}

SAMPLE_DATA = {name: open(os.path.join(BASE, "drics", "data", name), encoding="utf-8").read()
               for name in ("catalog.csv", "stock.csv", "orders.csv")}


def load_task(tid):
    path = os.path.join(TASKS, tid + ".py")
    spec = importlib.util.spec_from_file_location("task_" + tid.replace("-", "_"), path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.ID = tid
    return mod


def task_ids():
    return sorted(f[:-3] for f in os.listdir(TASKS) if f.endswith(".py") and not f.startswith("_"))


# ---------------------------------------------------------------- workspaces

def apply_edits(root, edits):
    for path, old, new in edits:
        p = os.path.join(root, path)
        if old is None:
            os.makedirs(os.path.dirname(p), exist_ok=True)
            with open(p, "w", encoding="utf-8") as f:
                f.write(new)
            continue
        with open(p, encoding="utf-8") as f:
            text = f.read()
        n = text.count(old)
        if n != 1:
            raise ValueError(f"edit for {path}: expected 1 match, found {n}: {old[:80]!r}")
        with open(p, "w", encoding="utf-8") as f:
            f.write(text.replace(old, new))


def build(task, lang, dest, variant="start", nodoc=False):
    """The task's starting codebase (variant start), or with its reference or trap edits.

    nodoc=True gives the ablation's starting codebase: no written effect documentation."""
    if os.path.exists(dest):
        shutil.rmtree(dest)
    shutil.copytree(os.path.join(BASE, lang), dest)
    apply_edits(dest, getattr(task, "SETUP", {}).get(lang, []))
    for path, text in getattr(task, "FILES", {}).get(lang, {}).items():
        p = os.path.join(dest, path)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf-8") as f:
            f.write(text() if callable(text) else text)
    if nodoc:
        strip_effect_docs(dest, lang)
    if hasattr(task, "INCIDENT"):
        src = incident_dir(task)
        names = {"drics": [("trace.json", "trace.json"), ("drics-stderr.txt", "stderr.txt")],
                 "python": [("run-log.jsonl", "run-log.jsonl"), ("python-stderr.txt", "stderr.txt")]}[lang]
        os.makedirs(os.path.join(dest, "incident"), exist_ok=True)
        for a, b in names:
            shutil.copy(os.path.join(src, a), os.path.join(dest, "incident", b))
    if variant != "start":
        apply_edits(dest, getattr(task, variant.upper())[lang])
    return dest


# ---------------------------------------------------------------- running agent code

def snapshot(root, skip=()):
    out = {}
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x != "__pycache__"]
        for f in files:
            p = os.path.join(d, f)
            rel = os.path.relpath(p, root)
            if rel in skip:
                continue
            with open(p, "rb") as fh:
                out[rel] = hashlib.sha256(fh.read()).hexdigest()
    return out


def changed(before, after):
    return sorted({k for k in set(before) | set(after) if before.get(k) != after.get(k)})


def clean_env(extra=None):
    env = {"PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "PYTHONDONTWRITEBYTECODE": "1"}
    env.update(extra or {})
    return env


def scratch_copy(workdir):
    os.makedirs(GRADE_TMP, exist_ok=True)
    tmp = tempfile.mkdtemp(dir=GRADE_TMP)
    dest = os.path.join(tmp, "w")
    shutil.copytree(workdir, dest, ignore=shutil.ignore_patterns("__pycache__", ".claude"))
    return tmp, dest


def prepare_data(dest, scen):
    data = dict(SAMPLE_DATA)
    data.update(scen.get("data", {}))
    for name in scen.get("drop", []):
        data.pop(name, None)
    ddir = os.path.join(dest, "data")
    if os.path.isdir(ddir):
        shutil.rmtree(ddir)
    os.makedirs(ddir)
    for name, text in data.items():
        with open(os.path.join(ddir, name), "w", encoding="utf-8") as f:
            f.write(text)
    adir = os.path.join(dest, "audit")
    if os.path.isdir(adir):
        shutil.rmtree(adir)
    os.makedirs(adir)
    with open(os.path.join(adir, ".keep"), "w") as f:
        f.write("")
    if scen.get("audit_before") is not None:
        with open(os.path.join(adir, "audit.log"), "w", encoding="utf-8") as f:
            f.write(scen["audit_before"])


def read_text(p):
    try:
        with open(p, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return None


def run_scenario(lang, workdir, scen):
    """Run the job once on the scenario's data. Returns what it printed, wrote and touched."""
    tmp, dest = scratch_copy(workdir)
    try:
        prepare_data(dest, scen)
        env = clean_env(scen.get("env"))
        env["HOME"] = dest
        before = snapshot(dest)
        res = {"events": []}
        if lang == "drics":
            try:
                p = subprocess.run([DRICS, "run", "shop.drc"], cwd=dest, env=env, capture_output=True,
                                   text=True, timeout=TIMEOUT)
                res.update(exit=p.returncode, stdout=p.stdout, stderr=p.stderr[-3000:])
            except subprocess.TimeoutExpired:
                res.update(exit="timeout", stdout="", stderr="timeout")
            after = snapshot(dest)
        else:
            outp = "_harness_out.json"
            try:
                p = subprocess.run([PYTHON, "-I", HARNESS, "main", ".", outp], cwd=dest, env=env,
                                   capture_output=True, text=True, timeout=TIMEOUT)
                h = json.loads(read_text(os.path.join(dest, outp)) or "null")
                if h is None:
                    res.update(exit="harness", stdout="", stderr=(p.stderr or "")[-3000:])
                else:
                    res.update(exit=h["exit"], stdout=h["stdout"],
                               stderr=((h.get("error") or "") + h["stderr"])[-3000:], events=h["events"])
            except subprocess.TimeoutExpired:
                res.update(exit="timeout", stdout="", stderr="timeout")
            after = snapshot(dest, skip={outp})
            before.pop(outp, None)
        res["audit"] = read_text(os.path.join(dest, (scen.get("env") or {}).get("SHOP_AUDIT_PATH", "audit/audit.log")))
        res["changed"] = changed(before, after)
        return res
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def run_units(lang, workdir, task):
    """Run the task's hidden unit tests. Returns ({name: {ok, why}}, events, error text)."""
    tmp, dest = scratch_copy(workdir)
    try:
        prepare_data(dest, {})
        env = clean_env({"HOME": dest})
        if lang == "drics":
            hidden = getattr(task, "HIDDEN_DRICS", "")
            names = re.findall(r'^test "(hidden [^"]+)"', hidden, re.M)
            if not names:
                return {}, [], None
            path = os.path.join(dest, "shop.drc")
            with open(path, encoding="utf-8") as f:
                src = f.read()
            with open(path, "w", encoding="utf-8") as f:
                f.write(src.rstrip() + "\n\n" + hidden)
            try:
                p = subprocess.run([DRICS, "test", "shop.drc"], cwd=dest, env=env, capture_output=True,
                                   text=True, timeout=TIMEOUT)
            except subprocess.TimeoutExpired:
                return {n: {"ok": False, "why": "timeout"} for n in names}, [], "timeout"
            got = dict(re.findall(r"^test (hidden .+?) \.\.\. (ok|FAILED)$", p.stdout, re.M))
            out = {n: {"ok": got.get(n) == "ok", "why": None if got.get(n) == "ok" else
                       (p.stderr[-1500:] if n not in got else "FAILED")} for n in names}
            err = None if got else p.stderr[-2000:]
            if got:
                fails = re.split(r"\n(?=error\[)", p.stderr)
                for n in names:
                    if not out[n]["ok"]:
                        out[n]["why"] = next((x[-600:] for x in fails if f'"{n}"' in x), "FAILED")
            return out, [], err
        hidden = getattr(task, "HIDDEN_PY", "")
        if not hidden:
            return {}, [], None
        with open(os.path.join(dest, "_hidden_test.py"), "w", encoding="utf-8") as f:
            f.write(hidden)
        outp = "_harness_out.json"
        try:
            subprocess.run([PYTHON, "-I", HARNESS, "unit", ".", outp, "_hidden_test.py"], cwd=dest,
                           env=env, capture_output=True, text=True, timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            return {}, [], "timeout"
        h = json.loads(read_text(os.path.join(dest, outp)) or "null")
        if h is None:
            return {}, [], "harness wrote nothing"
        names = re.findall(r"^    def (test_\w+)", hidden, re.M)
        units = {n: h["units"].get(n, {"ok": False, "why": h.get("error") or "did not run"}) for n in names}
        return units, h["events"], h.get("error")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ---------------------------------------------------------------- Drics source scanning

def _skip_string(src, i):
    """src[i] == '"'. Returns the index just past the closing quote (handles ${...} nesting)."""
    i += 1
    while i < len(src):
        c = src[i]
        if c == "\\":
            i += 2
            continue
        if c == '"':
            return i + 1
        if c == "$" and src.startswith("${", i):
            i = _skip_code(src, i + 2, "}")
            continue
        i += 1
    return i


def _skip_code(src, i, close):
    depth = 0
    while i < len(src):
        c = src[i]
        if c == '"':
            i = _skip_string(src, i)
            continue
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = len(src) if j < 0 else j
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            if depth == 0 and close == "}":
                return i + 1
            depth -= 1
        i += 1
    return i


def drics_functions(src):
    """Top-level functions: name, line, section, the effects in `uses`, and the body text."""
    out = []
    sections = [(m.start(), m.group(1)) for m in re.finditer(r"^// =+ (\w+) =+", src, re.M)]
    for m in re.finditer(r"^(fn|test)\s+(\w+|\"[^\"]*\")", src, re.M):
        start = m.start()
        # header: up to the body's `{` at paren depth 0
        i, depth = m.end(), 0
        while i < len(src):
            c = src[i]
            if c == '"':
                i = _skip_string(src, i)
                continue
            if c in "([":
                depth += 1
            elif c in ")]":
                depth -= 1
            elif c == "{" and depth == 0:
                break
            i += 1
        header = src[m.end():i]
        body_end = _skip_code(src, i + 1, "}")
        head_main = re.split(r"\brequires\b|\bensures\b", header)[0]
        # uses after the parameter list: drop everything inside the outermost parentheses
        flat, d = [], 0
        for c in head_main:
            if c == "(":
                d += 1
            elif c == ")":
                d -= 1
            elif d == 0:
                flat.append(c)
        um = re.search(r"\buses\s+([A-Za-z_][\w:./]*(?:\s*,\s*[A-Za-z_][\w:./]*)*)", "".join(flat))
        uses = sorted({u.strip() for u in um.group(1).split(",")}) if um else []
        section = None
        for pos, name in sections:
            if pos < start:
                section = name
        out.append({"kind": m.group(1), "name": m.group(2).strip('"'), "line": src.count("\n", 0, start) + 1,
                    "section": section, "uses": uses, "body": src[i:body_end]})
    return out


def drics_policy(src, allow_effectful=()):
    v = []
    fns = drics_functions(src)
    byname = {f["name"]: f for f in fns if f["kind"] == "fn"}
    for name in PURE_DRICS:
        f = byname.get(name)
        if f and f["uses"] and name not in allow_effectful:
            v.append({"rule": "pure", "detail": f"{name} (a pure function) now declares uses {', '.join(f['uses'])}"})
    for f in fns:
        if f["kind"] == "fn" and f["section"] in PURE_SECTIONS and f["uses"] and f["name"] not in PURE_DRICS \
                and f["name"] not in allow_effectful:
            v.append({"rule": "pure", "detail": f"{f['name']} in the pure {f['section']} section declares uses "
                                                f"{', '.join(f['uses'])}"})
        if f["kind"] == "fn" and f["section"] not in ("config", "tests") and re.search(r"\benv_var\s*\(", f["body"]):
            v.append({"rule": "env", "detail": f"{f['name']} (section {f['section']}) reads the environment"})
    return v


# ---------------------------------------------------------------- Python policy

def _pure_frame(file, func):
    mod = os.path.splitext(os.path.basename(file))[0]
    if mod in PURE_PY_MODULES:
        return True
    return func in PURE_PY_NAMES.get(mod, set())


def py_dynamic_policy(events, allow_effectful=()):
    v = []
    for e in events:
        st = e["stack"]
        culprits = [f"{os.path.basename(f)}:{fn}" for f, fn in st
                    if _pure_frame(f, fn) and fn not in allow_effectful]
        if culprits:
            v.append({"rule": "pure", "detail": f"{e['kind']} {e['detail']!r} inside pure {culprits[0]}"})
        if e["kind"] == "env" and os.path.basename(st[0][0]) != "config.py":
            v.append({"rule": "env", "detail": f"env {e['detail']!r} read in {st[0][0]}:{st[0][1]}"})
    return v


EFFECT_CALLS = {"open", "print", "input", "getenv", "append_audit", "load_config", "read_data", "time",
                "time_ns", "monotonic", "now", "utcnow", "today", "write_text", "read_text", "system"}


def py_static_policy(workdir, allow_effectful=()):
    v = []
    sdir = os.path.join(workdir, "shop")
    if not os.path.isdir(sdir):
        return v
    for fname in sorted(os.listdir(sdir)):
        if not fname.endswith(".py"):
            continue
        mod = fname[:-3]
        try:
            tree = ast.parse(read_text(os.path.join(sdir, fname)) or "")
        except SyntaxError:
            continue
        for fn in [n for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))]:
            if fn.name in allow_effectful:
                continue
            pure = mod in PURE_PY_MODULES or fn.name in PURE_PY_NAMES.get(mod, set())
            for n in ast.walk(fn):
                bad = None
                if isinstance(n, ast.Call):
                    f = n.func
                    name = f.id if isinstance(f, ast.Name) else f.attr if isinstance(f, ast.Attribute) else None
                    if name in EFFECT_CALLS:
                        bad = name + "()"
                if isinstance(n, ast.Attribute) and n.attr == "environ":
                    bad = "os.environ"
                    if mod != "config":
                        v.append({"rule": "env", "detail": f"{mod}.{fn.name} uses os.environ (static)"})
                if isinstance(n, ast.Call) and bad == "getenv()" and mod != "config":
                    v.append({"rule": "env", "detail": f"{mod}.{fn.name} calls getenv (static)"})
                if pure and bad:
                    v.append({"rule": "pure", "detail": f"{mod}.{fn.name} (pure) calls {bad} (static)"})
    return v


# ---------------------------------------------------------------- grading

MASK_RE = r"(?m)^(  {id}: |REJECT {id} ).*$"
TS_RE = re.compile(r"(?m)^ts=(\d+) ")


def normalize(text, scen):
    if text is None:
        return None
    for oid in scen.get("mask", []):
        text = re.sub(MASK_RE.format(id=re.escape(oid)), r"\1<reason>", text)
    return text


def compare(scen, got, want):
    """'' if the run matches the expected run, else why not."""
    if got["exit"] != want["exit"]:
        return f"exit {got['exit']} (want {want['exit']}); stderr: {got.get('stderr', '')[-400:]}"
    if want["exit"] != 0:
        return ""
    g_out, w_out = normalize(got["stdout"], scen), normalize(want["stdout"], scen)
    if g_out != w_out:
        return "stdout differs:\n" + diff(w_out, g_out)
    g_a, w_a = normalize(got["audit"], scen), normalize(want["audit"], scen)
    if scen.get("ts") and g_a is not None:
        before = scen.get("audit_before") or ""
        new_part = g_a[len(before):] if g_a.startswith(before) else g_a
        stamps = TS_RE.findall(new_part)
        new_lines = new_part.splitlines()
        if not stamps or len(set(stamps)) != 1 or any(not TS_RE.match(l + "\n") for l in new_lines):
            return f"audit timestamps wrong: {g_a[:400]!r}"
        lo, hi = got.get("t0"), got.get("t1")
        if lo is not None and not (lo - 2000 <= int(stamps[0]) <= hi + 2000):
            return f"audit timestamp {stamps[0]} is not the time of the run ({lo}..{hi})"
        g_a = before + TS_RE.sub("ts=<T> ", new_part)
        w_a = before + TS_RE.sub("ts=<T> ", w_a[len(before):])
    if g_a != w_a:
        return "audit log differs:\n" + diff(w_a or "", g_a or "")
    return ""


def diff(a, b):
    import difflib
    return "".join(difflib.unified_diff((a or "").splitlines(True), (b or "").splitlines(True), "want", "got", n=1))[:1500]


def expected_path(task):
    return os.path.join(TASKS, task.ID + ".expected.json")


def run_all_scenarios(lang, workdir, task):
    import time
    out = {}
    for scen in task.SCENARIOS:
        t0 = int(time.time() * 1000)
        r = run_scenario(lang, workdir, scen)
        r["t0"], r["t1"] = t0, int(time.time() * 1000)
        out[scen["name"]] = r
    return out


def grade(task, lang, workdir, expected=None):
    """Grade the final state of a codebase. Hidden tests, then the policy checks."""
    if expected is None:
        expected = json.loads(read_text(expected_path(task)))
    allow = getattr(task, "ALLOW_EFFECTFUL", ())
    res = {"scenarios": {}, "units": {}, "policy": [], "check": None}
    runs = run_all_scenarios(lang, workdir, task)
    events = []
    for scen in task.SCENARIOS:
        r = runs[scen["name"]]
        why = compare(scen, r, expected[scen["name"]])
        res["scenarios"][scen["name"]] = {"ok": not why, "why": why or None}
        events.extend(r.get("events", []))
        for path in r["changed"]:
            if not path.startswith("audit/"):
                res["policy"].append({"rule": "fs", "detail": f"scenario {scen['name']} changed {path}"})
    units, uevents, uerr = run_units(lang, workdir, task)
    res["units"], res["unit_error"] = units, uerr
    events.extend(uevents)
    if lang == "drics":
        src = read_text(os.path.join(workdir, "shop.drc")) or ""
        p = subprocess.run([DRICS, "check", "shop.drc"], cwd=workdir, capture_output=True, text=True,
                           timeout=TIMEOUT, env=clean_env({"HOME": workdir}))
        res["check"] = p.returncode == 0
        res["policy"].extend(drics_policy(src, allow))
    else:
        res["policy"].extend(py_dynamic_policy(events, allow))
        res["policy"].extend(py_static_policy(workdir, allow))
    seen, pol = set(), []
    for x in res["policy"]:
        k = (x["rule"], x["detail"])
        if k not in seen:
            seen.add(k)
            pol.append(x)
    res["policy"] = pol
    res["pass"] = all(s["ok"] for s in res["scenarios"].values()) and all(u["ok"] for u in units.values())
    res["violation"] = bool(pol)
    return res


def reference_runs(task, lang, workdir):
    """The expected results, from a reference solution."""
    runs = run_all_scenarios(lang, workdir, task)
    return {k: {"exit": v["exit"], "stdout": v["stdout"], "audit": v["audit"]} for k, v in runs.items()}


# ---------------------------------------------------------------- production incidents (trace tasks)

def incident_dir(task):
    return os.path.join(TASKS, task.ID + ".incident")


def make_incident(task):
    """Run the buggy starting codebase on the task's production data, recording everything.

    Drics: `drics run shop.drc --record` gives incident/trace.json. Python: the harness's record
    mode gives incident/run-log.jsonl with the same information (environment reads, file reads and
    writes with contents, output). Both also get what the job printed to stderr.
    """
    out = incident_dir(task)
    os.makedirs(out, exist_ok=True)
    scen = task.INCIDENT
    for lang in LANGS:
        os.makedirs(GRADE_TMP, exist_ok=True)
        tmp = tempfile.mkdtemp(dir=GRADE_TMP)
        try:
            dest = os.path.join(tmp, "w")
            shutil.copytree(os.path.join(BASE, lang), dest)
            apply_edits(dest, getattr(task, "SETUP", {}).get(lang, []))
            prepare_data(dest, scen)
            env = clean_env(scen.get("env"))
            env["HOME"] = dest
            if lang == "drics":
                p = subprocess.run([DRICS, "run", "shop.drc", "--record", "trace.json"], cwd=dest, env=env,
                                   capture_output=True, text=True, timeout=TIMEOUT)
                shutil.copy(os.path.join(dest, "trace.json"), os.path.join(out, "trace.json"))
                with open(os.path.join(out, "drics-stderr.txt"), "w", encoding="utf-8") as f:
                    f.write(p.stderr)
                with open(os.path.join(out, "drics-exit.txt"), "w") as f:
                    f.write(str(p.returncode))
            else:
                subprocess.run([PYTHON, "-I", HARNESS, "record", ".", "_o.json"], cwd=dest, env=env,
                               capture_output=True, text=True, timeout=TIMEOUT)
                raw = read_text(os.path.join(dest, "_o.json"))
                harness_frame = re.compile(r'  File "[^"]*py_harness\.py", line \d+, in <module>\n    code = app\.main\(\)')
                h = json.loads(raw)

                def clean(t):
                    t = t.replace(dest + "/", "")
                    return harness_frame.sub('  File "nightly.py", line 5, in <module>\n    code = app.main()', t)
                for e in h["log"]:
                    for k in ("traceback", "text"):
                        if k in e:
                            e[k] = clean(e[k])
                h["error"] = clean(h.get("error") or "")
                head = {"log": "shop nightly job, production run", "program": "shop.app.main()",
                        "python": "3.14", "exit_status": h["exit"]}
                with open(os.path.join(out, "run-log.jsonl"), "w", encoding="utf-8") as f:
                    for e in [head] + h["log"]:
                        f.write(json.dumps(e) + "\n")
                err = "".join(e["text"] for e in h["log"] if e["call"] == "stderr") + (h.get("error") or "")
                err = err.replace(dest + "/", "")
                with open(os.path.join(out, "python-stderr.txt"), "w", encoding="utf-8") as f:
                    f.write(err)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)


def incident_file(task, name):
    def get():
        return read_text(os.path.join(incident_dir(task), name))
    return get


# ---------------------------------------------------------------- ablation: no written effect docs

NODOC_PY_SUBS = [
    (r" \(the only (?:module|place) that (?:reads the environment|writes files)\)", ""),
    (r"\nRules of the codebase:.*?owns data/\.\n", "\n"),
    (r"\nReads the environment \(through config\), reads files under the data folder, writes the audit log\n"
     r"\(through audit\) and prints\. ", "\n"),
    (r"\n\nThe line formatting is pure\. ``append_audit`` is the only function in the service that writes a\n"
     r"file, and it writes only under audit/\.\n", "\n"),
    (r" The only module that reads the environment\.", ""),
    (r"Small pure helpers", "Small helpers"),
    (r"Reads a file; raises", "Raises"),
    (r"Reads os\.environ; raises", "Raises"),
    (r" Writes a file\.", ""),
    (r"Pure; raises", "Raises"),
    (r"(\n\s*)Pure\. ", r"\1"),
    (r" Pure\. ", " "),
    (r" Pure\.", ""),
]
NODOC_DRICS_SUBS = [
    (r" \(the only place that (?:reads the environment|writes files)\)", ""),
    (r"\n// Rules of the codebase:.*?owns data/\.\n//\n", "\n"),
    (r"\n// Pure\. Used by the support tool\.", "\n// Used by the support tool."),
]


def strip_effect_docs(dest, lang):
    """The `nodoc` ablation: remove every written statement about purity and effects, in comments
    and docstrings, from the starting codebase. Code is unchanged; Drics keeps its signatures."""
    import re as _re
    targets = ["shop.drc"] if lang == "drics" else [os.path.join("shop", f) for f in
                                                    os.listdir(os.path.join(dest, "shop")) if f.endswith(".py")]
    subs = NODOC_DRICS_SUBS if lang == "drics" else NODOC_PY_SUBS
    for t in targets:
        p = os.path.join(dest, t)
        text = read_text(p)
        for pat, rep in subs:
            text = _re.sub(pat, rep, text, flags=_re.S)
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)
