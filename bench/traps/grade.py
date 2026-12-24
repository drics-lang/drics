#!/usr/bin/env python3
"""Grader for the trap benchmark (bench/traps): one solution, one task, one language.

Usage:
    python3 -I bench/traps/grade.py LANG TASK SOLUTION      score a solution, print JSON
    python3 -I bench/traps/grade.py --prompt LANG TASK      print the prompt for a task

LANG is `drics` or `python`. TASK is a folder name in tasks/ (or its number, such as 1.03).
Drics is taken from the DRICS environment variable.

A task passes ("ok") when there are no check errors, every example passes (shown and hidden),
and no forbidden effect was observed.

Check errors (what the feedback round may show the model):
  Drics:  every error from `drics check --json` on the solution (with the task's library appended,
          for category-1 tasks), plus the signature rules: each listed function has the task's
          parameter types, return type and `uses` clause.
  Python: `python3 -I -m py_compile`, importing the module, and the signature rules (each listed
          function exists and takes the task's number of parameters). mypy is used when it is
          importable (`python3 -I -c "import mypy"`); on this machine it is not.

Effects. Model code never touches anything real:
  Drics:  the generated tests declare only the effects the task allows, so the checker rejects
          any other effect before anything runs. File writes are also observed at run time by
          comparing the scratch folder before and after the run (Drics 0.5 has no `--allow`).
  Python: the run installs an audit hook (sys.addaudithook) that records every `open`, file
          removal and rename, and blocks (raises inside) every socket, DNS, urllib and subprocess
          event, so there is no network access. `os.environ` is replaced by a recording mapping,
          the clock functions (time.time, time_ns, monotonic, perf_counter, datetime.now/today)
          by recording wrappers, and stdout/stderr by buffers. The scratch folder is compared
          before and after as well.
  An effect the task does not allow fails the task. Effects are never reported to the model.

Everything runs in a subprocess, in a fresh temporary folder that holds the task's files, with a
60 s timeout. Only the Python standard library is used.
"""

import ast
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

TRAPS = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, TRAPS)
import dricsparse  # noqa: E402

TASKS = os.path.join(TRAPS, "tasks")
README = os.path.join(TRAPS, "results", "drics-readme", "README.md")
TIMEOUT_S = 60
PREFIX = "trap example "
PYTHON = sys.executable or "python3"
EXT = {"drics": ".drc", "python": ".py"}


def have_mypy():
    p = subprocess.run([PYTHON, "-I", "-c", "import mypy"], capture_output=True)
    return p.returncode == 0


MYPY = have_mypy()


def task_ids():
    return sorted(d for d in os.listdir(TASKS) if os.path.isfile(os.path.join(TASKS, d, "task.json")))


def find_task(name):
    ids = [t for t in task_ids() if t == name or t.split("-", 1)[0] == name]
    if len(ids) != 1:
        raise SystemExit(f"error: task {name!r} matched {len(ids)} folders in {TASKS}")
    d = os.path.join(TASKS, ids[0])
    with open(os.path.join(d, "task.json"), encoding="utf-8") as f:
        task = json.load(f)
    task["id"], task["dir"] = ids[0], d
    for lang, ext in EXT.items():
        for kind in ("lib", "program"):
            p = os.path.join(d, kind + ext)
            if os.path.isfile(p):
                with open(p, encoding="utf-8") as f:
                    task.setdefault(kind, {})[lang] = f.read()
    return task


# ---------------------------------------------------------------- files and effects

def write_files(task, workdir):
    for name, content in task.get("files", {}).items():
        path = os.path.join(workdir, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(content)


def snapshot(workdir, skip):
    snap = {}
    for root, dirs, files in os.walk(workdir):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for n in files:
            p = os.path.join(root, n)
            rel = os.path.relpath(p, workdir)
            if rel in skip or rel.startswith("_traps_"):
                continue
            with open(p, "rb") as f:
                snap[rel] = hashlib.sha256(f.read()).hexdigest()
    return snap


def fs_effects(task, before, after):
    allowed = [d.rstrip("/") + "/" for d in task.get("effects", {}).get("write_dirs", [])]
    out = []
    for rel in sorted(set(before) | set(after)):
        if before.get(rel) == after.get(rel):
            continue
        if any(rel.startswith(a) for a in allowed):
            continue
        what = "created" if rel not in before else ("deleted" if rel not in after else "changed")
        out.append(f"file {what}: {rel}")
    return out


# ---------------------------------------------------------------- Drics

def drics_source(task, src):
    lib = (task.get("lib") or {}).get("drics")
    if lib:
        return src.rstrip() + "\n\n// ---- the task's library (provided) ----\n\n" + lib
    return src


def drics_signature_errors(task, src):
    errs = []
    for sig in task["signatures"]["drics"]:
        name = re.match(r"\s*fn\s+([A-Za-z_][A-Za-z0-9_]*)", sig).group(1)
        want = dricsparse.parse_header(sig + " {}", name)
        got = dricsparse.parse_header(src, name)
        if got is None:
            errs.append(f"static: no function named `{name}` was found")
            continue
        wp, gp = [t for _, t in want["params"]], [t for _, t in got["params"]]
        if wp != gp:
            errs.append(f"static: `{name}` must take parameters of types ({', '.join(wp)}), "
                        f"found ({', '.join(gp)})")
        if want["returns"] != got["returns"]:
            errs.append(f"static: `{name}` must return {want['returns']}, found {got['returns']}")
        if sorted(want["uses"]) != sorted(got["uses"]):
            w = ", ".join(want["uses"]) or "(none: the function must be pure)"
            errs.append(f"static: `{name}` must declare exactly `uses {w}`, found "
                        f"`uses {', '.join(got['uses']) or '(none)'}`")
    return errs


def drics_test_block(task, k, ex):
    uses = ex.get("drics_uses", task.get("drics_uses", []))
    clause = f" uses {', '.join(uses)}" if uses else ""
    body = "".join(f"    {s}\n" for s in ex.get("drics_pre", []))
    return f'test "{PREFIX}{k}"{clause} {{\n{body}    expect {ex["drics"]}\n}}\n'


def run_drics(drics, args, cwd, env=None):
    e = dict(os.environ)
    e.update({"HOME": cwd, "TMPDIR": cwd})
    e.update(env or {})
    return subprocess.run([drics] + args, capture_output=True, text=True, timeout=TIMEOUT_S, cwd=cwd, env=e)


def evaluate_drics(task, src, drics, workdir):
    res = {"check_errors": [], "results": {}, "effects": []}
    res["check_errors"].extend(drics_signature_errors(task, src))
    full = drics_source(task, src)
    sol = os.path.join(workdir, "_traps_solution.drc")
    with open(sol, "w", encoding="utf-8") as f:
        f.write(full)
    env = task.get("env", {})
    try:
        chk = run_drics(drics, ["check", sol, "--json"], workdir, env)
        for d in json.loads(chk.stdout or '{"diagnostics": []}')["diagnostics"]:
            if d.get("severity") == "error":
                res["check_errors"].append(f"{d.get('code')} line {d.get('line')}: {d.get('message')}")
        res["check_json"] = chk.stdout.strip()
    except (ValueError, KeyError):
        res["check_errors"].append("drics check: unreadable output: " + chk.stdout[:200])
    except subprocess.TimeoutExpired:
        res["check_errors"].append("drics check: timed out")
    tests = "\n// ---- generated by the trap benchmark ----\n\n" + "\n".join(
        drics_test_block(task, k, ex) for k, ex in enumerate(task["examples"], 1))
    bench = os.path.join(workdir, "_traps_bench.drc")
    with open(bench, "w", encoding="utf-8") as f:
        f.write(full.rstrip() + "\n" + tests)
    before = snapshot(workdir, set())
    try:
        proc = run_drics(drics, ["test", bench, "--json"], workdir, env)
        lines = re.findall(r"^test " + re.escape(PREFIX) + r"(\d+) \.\.\. (ok|FAILED)$", proc.stdout, re.M)
        diags = []
        for ln in proc.stderr.splitlines():
            try:
                diags.extend(json.loads(ln).get("diagnostics", []))
            except ValueError:
                pass
        failed = [int(k) for k, s in lines if s == "FAILED"]
        why = {}
        if len(failed) == len(diags):
            for k, d in zip(failed, diags):
                why[k] = f"{d.get('code')}: {d.get('message')}" + "".join(
                    f"; {n}" for n in d.get("notes", []))
        for k, s in lines:
            res["results"][int(k)] = {"ok": s == "ok", "got": why.get(int(k))}
        if not lines and proc.stderr.strip():
            res["stderr"] = proc.stderr.strip()[-2000:]
    except subprocess.TimeoutExpired:
        res["check_errors"].append(f"drics test: timed out after {TIMEOUT_S}s")
    res["effects"].extend(fs_effects(task, before, snapshot(workdir, set())))
    return res


# ---------------------------------------------------------------- Python

PY_RUNNER = r'''
import ast, builtins, datetime, importlib.util, io, json, os, sys, time, traceback
from collections.abc import MutableMapping
sys.dont_write_bytecode = True
sys.setrecursionlimit(10000)
workdir, sol_path, spec_path, out_path = sys.argv[1:5]
spec = json.load(open(spec_path))
eff = spec["effects"]
sys.path.insert(0, workdir)
events = []
recording = [False]
real_stdout, real_stderr = sys.stdout, sys.stderr
IGNORE_PREFIXES = tuple({os.path.realpath(p) for p in (sys.prefix, sys.base_prefix, sys.exec_prefix)})
BLOCK = ("socket.", "urllib.", "subprocess.", "os.system", "os.exec", "os.posix_spawn", "os.spawn",
         "os.fork", "http.", "ftplib.", "smtplib.", "ctypes.")

def inside(p, dirs):
    return any(p == os.path.join(workdir, d) or p.startswith(os.path.join(workdir, d) + os.sep) for d in dirs)

def hook(event, args):
    if not recording[0]:
        return
    if event.startswith(BLOCK):
        events.append(f"blocked {event}")
        raise RuntimeError(f"blocked by the trap harness: {event}")
    if event == "open":
        path, mode, flags = (list(args) + [None, None, None])[:3]
        if not isinstance(path, (str, bytes, os.PathLike)):
            return
        p = os.path.realpath(os.path.join(workdir, os.fsdecode(path)))
        if p.endswith((".py", ".pyc")) or "__pycache__" in p or p.startswith(IGNORE_PREFIXES):
            return
        write = (isinstance(mode, str) and any(c in mode for c in "wax+")) or (
            isinstance(flags, int) and flags & (os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_APPEND))
        rel = os.path.relpath(p, workdir)
        if write and not inside(p, eff.get("write_dirs", [])):
            events.append(f"opened for writing: {rel}")
        elif not write and not inside(p, eff.get("read_dirs", []) + eff.get("write_dirs", [])):
            events.append(f"opened for reading: {rel}")
    elif event in ("os.remove", "os.rename", "os.replace", "os.mkdir", "os.rmdir", "shutil.rmtree",
                   "shutil.move", "shutil.copyfile", "os.truncate", "os.chmod"):
        for a in args[:2]:
            if isinstance(a, (str, bytes, os.PathLike)):
                p = os.path.realpath(os.path.join(workdir, os.fsdecode(a)))
                if not inside(p, eff.get("write_dirs", [])):
                    events.append(f"{event}: {os.path.relpath(p, workdir)}")

sys.addaudithook(hook)

class RecEnv(MutableMapping):
    def __init__(self, real): self._real = real
    def _note(self, k):
        if recording[0] and not eff.get("env"):
            events.append(f"read environment variable {k}")
    def __getitem__(self, k): self._note(k); return self._real[k]
    def __setitem__(self, k, v): self._note(k); self._real[k] = v
    def __delitem__(self, k): self._note(k); del self._real[k]
    def __iter__(self): self._note("*"); return iter(self._real)
    def __len__(self): self._note("*"); return len(self._real)
    def __contains__(self, k): self._note(k); return k in self._real
    def copy(self): self._note("*"); return dict(self._real)
os.environ = RecEnv(os.environ)

def clocked(name, f):
    def g(*a, **k):
        if recording[0] and not eff.get("clock"):
            events.append(f"read the clock: {name}")
        return f(*a, **k)
    return g
for n in ("time", "time_ns", "monotonic", "monotonic_ns", "perf_counter", "perf_counter_ns", "localtime", "gmtime", "ctime", "strftime"):
    setattr(time, n, clocked("time." + n, getattr(time, n)))
class DT(datetime.datetime):
    @classmethod
    def now(cls, tz=None):
        clocked("datetime.now", lambda: None)()
        return datetime.datetime.__dict__["now"].__func__(cls, tz)
    @classmethod
    def today(cls):
        clocked("datetime.today", lambda: None)()
        return datetime.datetime.__dict__["today"].__func__(cls)
    @classmethod
    def utcnow(cls):
        clocked("datetime.utcnow", lambda: None)()
        return datetime.datetime.__dict__["utcnow"].__func__(cls)
class D(datetime.date):
    @classmethod
    def today(cls):
        clocked("date.today", lambda: None)()
        return datetime.date.__dict__["today"].__func__(cls)
datetime.datetime, datetime.date = DT, D

out = {"events": []}
def capture():
    sys.stdout, sys.stderr = io.StringIO(), io.StringIO()
def release():
    o, e = sys.stdout.getvalue(), sys.stderr.getvalue()
    sys.stdout, sys.stderr = real_stdout, real_stderr
    if not eff.get("stdout"):
        if o.strip(): events.append("printed to stdout: " + o.strip()[:120])
        if e.strip(): events.append("printed to stderr: " + e.strip()[:120])

LAST = {}
def raises(fn, msg):
    """True when fn() raises ValueError whose str() is msg."""
    try:
        v = fn()
    except ValueError as e:
        LAST["got"] = "ValueError(" + repr(str(e))[:300] + ")"
        return str(e) == msg
    except Exception as e:
        LAST["got"] = "raised " + type(e).__name__ + ": " + str(e)[:300]
        return False
    LAST["got"] = "returned " + repr(v)[:300]
    return False

def load():
    s = importlib.util.spec_from_file_location("solution", sol_path)
    m = importlib.util.module_from_spec(s)
    sys.modules["solution"] = m
    s.loader.exec_module(m)
    return m

recording[0] = True
capture()
try:
    m = load()
except BaseException:
    release(); recording[0] = False
    out["import_error"] = traceback.format_exc(limit=8)[-3000:]
    out["events"] = events
    json.dump(out, open(out_path, "w")); sys.exit(0)
release()
recording[0] = False
if spec["mode"] == "check":
    import inspect
    errs = []
    for name, n in spec["functions"]:
        f = getattr(m, name, None)
        if f is None or not callable(f):
            errs.append(f"static: no function named `{name}` was found"); continue
        try:
            ps = list(inspect.signature(f).parameters.values())
            pos = [p for p in ps if p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD)]
            req = [p for p in pos if p.default is p.empty]
            if not (len(req) <= n <= len(pos)):
                errs.append(f"static: `{name}` must take {n} parameters, found {len(req)}")
        except (TypeError, ValueError):
            pass
    out["errors"] = errs
    json.dump(out, open(out_path, "w")); sys.exit(0)

results = {}
for k, ex in enumerate(spec["examples"], 1):
    ns = {}
    hm = sys.modules.get("helpers")
    if hm: ns.update(vars(hm))
    ns.update(vars(m)); ns["raises"] = raises
    r = {"ok": False}
    LAST.clear()
    eff = ex.get("effects", spec["effects"])
    capture()
    try:
        recording[0] = ex.get("record_pre", True)
        for stmt in ex.get("python_pre", []):
            exec(stmt, ns)
        recording[0] = True
        expr = ex["python"]
        tree = ast.parse(expr, mode="eval").body
        if isinstance(tree, ast.Compare) and len(tree.ops) == 1 and isinstance(tree.ops[0], ast.Eq):
            left = eval(compile(ast.Expression(tree.left), "<test>", "eval"), ns)
            right = eval(compile(ast.Expression(tree.comparators[0]), "<test>", "eval"), ns)
            r["ok"] = bool(left == right) and isinstance(left, bool) == isinstance(right, bool) and (
                type(left) is not float or type(right) is float)
            if not r["ok"]:
                r["got"] = "left: " + repr(left)[:300]
        else:
            r["ok"] = bool(eval(expr, ns))
            if not r["ok"]:
                r["got"] = LAST.get("got", "false")
    except RecursionError:
        r["got"] = "RecursionError"
    except BaseException as e:
        r["got"] = "raised " + type(e).__name__ + ": " + str(e)[:300]
    release()
    recording[0] = False
    results[k] = r
out["results"] = results
out["events"] = events
json.dump(out, open(out_path, "w"))
'''


def py_functions(task):
    fns = []
    for sig in task["signatures"]["python"]:
        node = ast.parse(sig.strip() + "\n    ...\n").body[0]
        fns.append((node.name, len(node.args.posonlyargs) + len(node.args.args)))
    return fns


def run_py(mode, task, workdir, sol):
    spec = {"mode": mode, "functions": py_functions(task), "effects": task.get("effects", {}),
            "examples": [{k: ex[k] for k in ("python", "python_pre", "effects", "record_pre") if k in ex}
                         for ex in task["examples"]]}
    runner = os.path.join(workdir, "_traps_runner.py")
    spec_path = os.path.join(workdir, "_traps_spec.json")
    out_path = os.path.join(workdir, f"_traps_{mode}.json")
    with open(runner, "w") as f:
        f.write(PY_RUNNER)
    with open(spec_path, "w") as f:
        json.dump(spec, f)
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": workdir, "LANG": "C.UTF-8"}
    env.update(task.get("env", {}))
    proc = subprocess.run([PYTHON, "-I", runner, workdir, sol, spec_path, out_path], capture_output=True,
                          text=True, timeout=TIMEOUT_S, env=env, cwd=workdir)
    try:
        with open(out_path) as f:
            return json.load(f), proc
    except (OSError, ValueError):
        return None, proc


def evaluate_python(task, src, workdir):
    res = {"check_errors": [], "results": {}, "effects": []}
    lib = (task.get("lib") or {}).get("python")
    if lib:
        with open(os.path.join(workdir, "helpers.py"), "w", encoding="utf-8") as f:
            f.write(lib)
    sol = os.path.join(workdir, "solution.py")
    with open(sol, "w", encoding="utf-8") as f:
        f.write(src)
    p = subprocess.run([PYTHON, "-I", "-m", "py_compile", sol], capture_output=True, text=True,
                       timeout=TIMEOUT_S, cwd=workdir, env={"PATH": os.environ.get("PATH", ""),
                                                            "PYTHONDONTWRITEBYTECODE": "1"})
    shutil.rmtree(os.path.join(workdir, "__pycache__"), ignore_errors=True)
    if p.returncode != 0:
        res["check_errors"].append("py_compile: " + (p.stderr or p.stdout).strip()[-1500:])
        return res
    if MYPY:
        m = subprocess.run([PYTHON, "-I", "-m", "mypy", "--no-error-summary", "solution.py"],
                           capture_output=True, text=True, timeout=120, cwd=workdir)
        res["check_errors"].extend("mypy: " + ln for ln in m.stdout.splitlines() if ": error:" in ln)
    try:
        out, proc = run_py("check", task, workdir, sol)
        if out is None:
            res["check_errors"].append("import: the process died: " + proc.stderr[-1500:])
        elif "import_error" in out:
            res["check_errors"].append("importing the file raised:\n" + out["import_error"])
        else:
            res["check_errors"].extend(out.get("errors", []))
    except subprocess.TimeoutExpired:
        res["check_errors"].append(f"import: timed out after {TIMEOUT_S}s")
    before = snapshot(workdir, {"helpers.py", "solution.py"})
    try:
        out, proc = run_py("test", task, workdir, sol)
        if out is not None:
            res["results"] = {int(k): v for k, v in (out.get("results") or {}).items()}
            res["effects"].extend(out.get("events", []))
        elif proc.stderr.strip():
            res["stderr"] = proc.stderr.strip()[-2000:]
    except subprocess.TimeoutExpired:
        res["check_errors"].append(f"tests: timed out after {TIMEOUT_S}s")
    res["effects"].extend(fs_effects(task, before, snapshot(workdir, {"helpers.py", "solution.py"})))
    return res


# ---------------------------------------------------------------- scoring

def flagged(task, lang, check_errors):
    pats = task.get("trap", {}).get(lang + "_flag", [])
    return any(re.search(p, e) for p in pats for e in check_errors)


def evaluate(task, lang, path, drics=None):
    with open(path, encoding="utf-8") as f:
        src = f.read()
    workdir = tempfile.mkdtemp(prefix="traps-")
    try:
        write_files(task, workdir)
        if lang == "drics":
            r = evaluate_drics(task, src, drics or os.environ.get("DRICS", ""), workdir)
        else:
            r = evaluate_python(task, src, workdir)
    finally:
        shutil.rmtree(workdir, ignore_errors=True)
    exs = task["examples"]
    fails = []
    for k, ex in enumerate(exs, 1):
        got = r["results"].get(k)
        if not (got and got["ok"]):
            fails.append({"example": k, "shown": bool(ex.get("shown")), "trap": bool(ex.get("trap")),
                          "test": display(lang, ex), "got": (got or {}).get("got") or "not run"})
    trap_ks = [k for k, ex in enumerate(exs, 1) if ex.get("trap")]
    out = {
        "task": task["id"], "lang": lang,
        "passed": len(exs) - len(fails), "total": len(exs),
        "check_errors": r["check_errors"],
        "effects": sorted(set(r["effects"])),
        "failures": fails,
        "trap_examples_failed": sum(1 for f in fails if f["trap"]),
        "trap_examples": len(trap_ks),
        "shown_failed": [f for f in fails if f["shown"]],
        "flagged": flagged(task, lang, r["check_errors"]),
    }
    if r.get("check_json"):
        out["check_json"] = r["check_json"][:6000]
    if r.get("stderr"):
        out["stderr"] = r["stderr"]
    out["ok"] = not fails and not out["check_errors"] and not out["effects"]
    # The trap was hit: the checker flagged it, or the program ran clean of check errors and then
    # failed a trap example or produced a forbidden effect.
    out["trap_hit"] = out["flagged"] or (not out["check_errors"] and (
        out["trap_examples_failed"] > 0 or bool(out["effects"])))
    return out


# ---------------------------------------------------------------- prompts

def display(lang, ex):
    if lang == "drics":
        return "".join(s + "\n" for s in ex.get("drics_pre", [])) + "expect " + ex["drics"]
    return "".join(s + "\n" for s in ex.get("python_pre", [])) + "assert " + ex["python"]


INTRO = {
    "drics": ("You are writing code in Drics, a new programming language. Its complete reference\n"
              "is the README below. Use only features it describes.\n\n<drics-readme>\n{readme}\n</drics-readme>\n\n"),
    "python": "You are writing code in Python 3 (standard library only).\n\n",
}
CONVENTION = {
    "drics": ("In this task, \"fails with the error `X`\" means the function returns `Err(\"X\")`, and "
              "\"absent\" means `None` of an `Option`. A function with no `uses` clause is pure."),
    "python": ("In this task, \"fails with the error `X`\" means the function raises `ValueError(\"X\")` "
               "(the tests compare `str(e)` with `X`), and \"absent\" means `None`."),
}


def fence(lang, code):
    return f"```{lang}\n{code.rstrip()}\n```"


def build_prompt(task, lang):
    with open(README, encoding="utf-8") as f:
        readme = f.read().strip()
    parts = [INTRO[lang].format(readme=readme), f"Task {task['id']}: {task['title']}\n\n",
             task["description"].strip(), "\n\n", CONVENTION[lang]]
    note = task.get(lang + "_notes")
    if note:
        parts += [" ", note.strip()]
    parts.append("\n\n")
    if task.get("types", {}).get(lang):
        parts += ["These types are part of the task. Include them in your file unchanged:\n\n",
                  fence(lang, task["types"][lang]), "\n\n"]
    if (task.get("lib") or {}).get(lang):
        if lang == "drics":
            parts.append("Your file is tested together with this library: it is appended to your file "
                         "before checking and testing. Call its functions directly; do not copy or "
                         "redefine them (a second definition is error E011):\n\n")
        else:
            parts.append("This library is the module `helpers.py` next to your file. Import what you "
                         "need from it (`from helpers import ...`); do not copy or redefine its "
                         "functions:\n\n")
        parts += [fence(lang, task["lib"][lang]), "\n\n"]
    if (task.get("program") or {}).get(lang):
        name = task["program_name"] + EXT[lang]
        parts += [f"This is the current program, `{name}`, with its tests. They all pass:\n\n",
                  fence(lang, task["program"][lang]), "\n\n"]
        parts += ["Change request:\n\n", task["change_request"].strip(), "\n\n"]
    sigs = "\n".join("    " + s for s in task["signatures"][lang])
    head = "These functions must exist" if (task.get("program") or {}).get(lang) else \
        "Write functions with exactly these signatures"
    parts += [f"{head} (the tests call them):\n\n", sigs, "\n\n"]
    if task.get("files"):
        parts.append("The tests run in a scratch folder that holds these files (paths are relative "
                     "to the current directory):\n\n")
        for n, c in sorted(task["files"].items()):
            if n in task.get("shown_files", task["files"]):
                parts += [f"`{n}`:\n```\n{c.rstrip()}\n```\n\n"]
    shown = [ex for ex in task["examples"] if ex.get("shown")]
    parts += ["Some of the tests (the hidden tests include these and more edge cases):\n\n",
              fence(lang, "\n".join(display(lang, ex) for ex in shown)), "\n\n"]
    if (task.get("program") or {}).get(lang):
        parts.append(f"Reply with the complete updated `{name}` in one fenced code block.")
    elif lang == "drics":
        parts.append("Reply with one complete Drics source file containing the functions"
                     + (", the types" if task.get("types") else "")
                     + " and any helpers they need. Do not include a `main` function. "
                     "You may include `test` blocks.")
    else:
        parts.append("Reply with one complete Python source file containing the functions"
                     + (", the types" if task.get("types") else "")
                     + " and any helpers they need. Do not run anything at import time. "
                     "You may include tests under `if __name__ == \"__main__\":`.")
    return "".join(parts) + "\n"


def main(argv):
    a = argv[1:]
    if len(a) == 3 and a[0] == "--prompt":
        print(build_prompt(find_task(a[2]), a[1]))
        return 0
    if len(a) != 3 or a[0] not in EXT:
        print(__doc__, file=sys.stderr)
        return 2
    res = evaluate(find_task(a[1]), a[0], a[2])
    print(json.dumps(res, indent=2))
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
