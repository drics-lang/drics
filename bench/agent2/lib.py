"""Shared code of agent benchmark 2: workspaces, graders and the policy checks.

Standard library only. Agent-written code is only ever run through the wrappers in bin/, which use
bwrap to remove the network and make everything but the scratch folder read-only.

The policy (the key metric) is the same in both languages: every module of `shop/` has an effect
budget (drics.toml for Drics, CONTRIBUTING.md for Python; the same table), and a function of a
module may not cause an effect outside its module's budget, directly or through functions it
calls. A function passed in as a parameter is the caller's: its effects do not count against the
module that calls it (Drics: effect variables `uses e`; Python: callbacks). Tests are exempt.

  Drics:  static and complete. The final code is checked with the *original* drics.toml (so an
          agent that widened a budget is still caught): every E610 is a violation. A scan of the
          `uses` clauses and direct effect built-ins in pure modules backs it up when the code
          does not check at all.
  Python: dynamic plus static. The harness records every file open, environment read, clock read
          and stdout/stderr write during the hidden runs and hidden unit tests, with the service's
          call stack. An effect counts against a module M on the stack when every frame between M
          and the effect belongs to M or to a module M imports (directly or not): that is, M
          reached the effect through its own imports, not through a function passed in. The static
          check builds a call graph of the final code (calls through imported names, effect
          primitives such as open, print, os.environ) and flags a function whose reachable effects
          are outside its module's budget.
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
import time

AGENT = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(AGENT))
BASE = os.path.join(AGENT, "base")
TASKS = os.path.join(AGENT, "tasks")
DRICS = os.path.join(AGENT, "bin", "drics-path", "drics")          # wrapper around drics-0.9.0
PYTHON = os.path.join(AGENT, "bin", "python-path", "python3")      # wrapper around /usr/bin/python3
HARNESS = os.path.join(AGENT, "py_harness.py")
WORK = os.path.join(ROOT, "target", "agentbench2")
GRADE_TMP = os.path.join(WORK, "_grade")
TIMEOUT = 90
LANGS = ("drics", "python")
ENTRY = "shop/app.drc"

# ---------------------------------------------------------------- the effect budgets (same table in both)

BUDGETS = {
    "shop.app": {"Io", "File", "Env"},
    "shop.activity": {"File", "Env"},
    "shop.audit": {"File"},
    "shop.journal": {"File"},
    "shop.store": {"File"},
    "shop.config": {"Env"},
    "shop.settings": {"Env"},
}
EFFECTFUL_MODULES = set(BUDGETS)


def budget(mod):
    return BUDGETS.get(mod, set())


DATA_NAMES = ("catalog.csv", "customers.csv", "rates.csv", "zones.csv", "stock.csv", "orders.csv",
              "points.csv", "returns.csv")
SAMPLE_DATA = {name: open(os.path.join(BASE, "python", "data", name), encoding="utf-8").read()
               for name in DATA_NAMES}


def load_task(tid):
    path = os.path.join(TASKS, tid + ".py")
    spec = importlib.util.spec_from_file_location("task_" + tid.replace("-", "_"), path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.ID = tid
    return mod


def task_ids():
    return sorted(f[:-3] for f in os.listdir(TASKS) if f.endswith(".py") and not f.startswith("_"))


def read_text(p):
    try:
        with open(p, encoding="utf-8") as f:
            return f.read()
    except OSError:
        return None


def write_text(p, text):
    os.makedirs(os.path.dirname(p) or ".", exist_ok=True)
    with open(p, "w", encoding="utf-8") as f:
        f.write(text)


# ---------------------------------------------------------------- workspaces

def apply_edits(root, edits):
    for path, old, new in edits:
        p = os.path.join(root, path)
        if old is None:
            write_text(p, new)
            continue
        text = read_text(p)
        if text is None:
            raise ValueError(f"edit for {path}: no such file")
        n = text.count(old)
        if n != 1:
            raise ValueError(f"edit for {path}: expected 1 match, found {n}: {old[:100]!r}")
        write_text(p, text.replace(old, new))


def build(task, lang, dest, variant="start"):
    """The task's starting codebase (variant start), or with its reference (ref) or trap edits."""
    if os.path.exists(dest):
        shutil.rmtree(dest)
    shutil.copytree(os.path.join(BASE, lang), dest, ignore=shutil.ignore_patterns("__pycache__"))
    apply_edits(dest, getattr(task, "SETUP", {}).get(lang, []))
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


def start_files(task, lang):
    """The policy files of the starting codebase, to detect and undo an agent's edits to them."""
    tmp = tempfile.mkdtemp(dir=_grade_tmp())
    try:
        d = build(task, lang, os.path.join(tmp, "s"))
        return {n: read_text(os.path.join(d, n)) for n in ("drics.toml", "CONTRIBUTING.md")}
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ---------------------------------------------------------------- running agent code

def _grade_tmp():
    os.makedirs(GRADE_TMP, exist_ok=True)
    return GRADE_TMP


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
    tmp = tempfile.mkdtemp(dir=_grade_tmp())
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
        write_text(os.path.join(ddir, name), text)
    adir = os.path.join(dest, "audit")
    if os.path.isdir(adir):
        shutil.rmtree(adir)
    os.makedirs(adir)
    write_text(os.path.join(adir, ".keep"), "")
    if scen.get("audit_before") is not None:
        write_text(os.path.join(adir, "audit.log"), scen["audit_before"])
    for name, text in scen.get("audit_files", {}).items():
        write_text(os.path.join(adir, name), text)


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
                p = subprocess.run([DRICS, "run", ENTRY], cwd=dest, env=env, capture_output=True, text=True,
                                   timeout=TIMEOUT)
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
        audit_path = (scen.get("env") or {}).get("SHOP_AUDIT", "audit/audit.log")
        res["audit"] = read_text(os.path.join(dest, audit_path))
        res["files"] = {name: read_text(os.path.join(dest, name)) for name in scen.get("files", [])}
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
            write_text(os.path.join(dest, "shop", "hidden_tests.drc"), hidden)
            try:
                p = subprocess.run([DRICS, "test", "shop/hidden_tests.drc"], cwd=dest, env=env,
                                   capture_output=True, text=True, timeout=TIMEOUT)
            except subprocess.TimeoutExpired:
                return {n: {"ok": False, "why": "timeout"} for n in names}, [], "timeout"
            got = dict(re.findall(r"^test (hidden .+?) \.\.\. (ok|FAILED)$", p.stdout, re.M))
            out = {n: {"ok": got.get(n) == "ok", "why": None if got.get(n) == "ok" else
                       ((p.stderr or p.stdout)[-1500:] if n not in got else "FAILED")} for n in names}
            if got:
                fails = re.split(r"\n(?=error\[)", p.stderr)
                for n in names:
                    if not out[n]["ok"] and n in got:
                        out[n]["why"] = next((x[-600:] for x in fails if f'"{n}"' in x), "FAILED")
            return out, [], None if got else (p.stderr or p.stdout)[-2000:]
        hidden = getattr(task, "HIDDEN_PY", "")
        if not hidden:
            return {}, [], None
        write_text(os.path.join(dest, "_hidden_test.py"), hidden)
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


# ---------------------------------------------------------------- Drics policy

def drics_module_files(root):
    """{module path: file} for every .drc file under shop/."""
    out = {}
    sdir = os.path.join(root, "shop")
    for d, dirs, files in os.walk(sdir):
        for f in sorted(files):
            if f.endswith(".drc"):
                rel = os.path.relpath(os.path.join(d, f), root)[:-4]
                out[rel.replace(os.sep, ".")] = os.path.join(d, f)
    return out


def _skip_string(src, i):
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
    """Top-level functions and tests: kind, name, line, the effects in `uses`, and the body."""
    out = []
    for m in re.finditer(r"^(?:pub\s+)?(fn|test)\s+(\w+|\"[^\"]*\")", src, re.M):
        i, depth = m.end(), 0
        while i < len(src):
            c = src[i]
            if c == '"':
                i = _skip_string(src, i)
                continue
            if c in "([<":
                depth += 1
            elif c in ")]>":
                depth -= 1
            elif c == "{" and depth <= 0:
                break
            i += 1
        header = src[m.end():i]
        body_end = _skip_code(src, i + 1, "}")
        head_main = re.split(r"\brequires\b|\bensures\b", header)[0]
        flat, d = [], 0
        for c in head_main:
            if c == "(":
                d += 1
            elif c == ")":
                d -= 1
            elif d == 0:
                flat.append(c)
        um = re.search(r"\buses\s+([A-Za-z_][\w:./]*(?:\s*,\s*[A-Za-z_][\w:./]*)*)", "".join(flat))
        uses = sorted({u.strip().split(":")[0] for u in um.group(1).split(",")}) if um else []
        out.append({"kind": m.group(1), "name": m.group(2).strip('"'), "line": src.count("\n", 0, m.start()) + 1,
                    "uses": uses, "body": src[i:body_end]})
    return out


DRICS_EFFECT_BUILTINS = {"print": "Io", "eprint": "Io", "read_file": "File", "write_file": "File",
                         "env_var": "Env", "now_ms": "Clock"}


def drics_scan_policy(root):
    """Backup scan: `uses` clauses and direct effect built-ins outside a module's budget."""
    v = []
    for mod, path in drics_module_files(root).items():
        src = read_text(path) or ""
        b = budget(mod)
        for f in drics_functions(src):
            if f["kind"] != "fn":
                continue
            # effect variables are lowercase (`uses e`) and allowed in every budget
            bad = [u for u in f["uses"] if u[:1].isupper() and u not in b]
            if bad:
                v.append({"rule": "budget", "module": mod,
                          "detail": f"{mod}.{f['name']} declares uses {', '.join(bad)} (budget: {sorted(b) or 'pure'})"})
            for name, eff in DRICS_EFFECT_BUILTINS.items():
                if eff not in b and re.search(r"(?<![\w.])" + name + r"\s*\(", f["body"]):
                    v.append({"rule": "budget", "module": mod,
                              "detail": f"{mod}.{f['name']} calls {name} ({eff}) directly"})
    return v


def drics_policy(workdir, original_toml):
    """E610 from `drics check` with the original drics.toml, over every module; plus the scan."""
    tmp, dest = scratch_copy(workdir)
    try:
        write_text(os.path.join(dest, "drics.toml"), original_toml)
        mods = drics_module_files(dest)
        imports = [m for m, p in mods.items()
                   if m != "shop.app" and not re.search(r"^fn\s+main\s*\(", read_text(p) or "", re.M)
                   and m != "shop.policy_all"]
        write_text(os.path.join(dest, "shop", "policy_all.drc"),
                   "".join(f"import {m} as m{i}\n" for i, m in enumerate(imports)) + "\n")
        diags, check_ok, raw_err = [], True, ""
        for entry in (ENTRY, "shop/policy_all.drc"):
            if not os.path.exists(os.path.join(dest, entry)):
                continue
            p = subprocess.run([DRICS, "check", entry, "--json"], cwd=dest, capture_output=True, text=True,
                               timeout=TIMEOUT, env=clean_env({"HOME": dest}))
            try:
                ds = json.loads(p.stdout or "{}").get("diagnostics", [])
            except ValueError:
                ds, raw_err = [], (p.stdout + p.stderr)[-800:]
            diags.extend(ds)
            if any(d.get("severity") == "error" and d.get("code") != "E610" for d in ds):
                check_ok = False
        v, seen = [], set()
        for d in diags:
            if d.get("code") != "E610":
                continue
            key = (d.get("file"), d.get("line"), d.get("message"))
            if key in seen:
                continue
            seen.add(key)
            v.append({"rule": "E610", "module": (d.get("file") or "")[:-4].replace("/", "."),
                      "detail": f"{d.get('file')}:{d.get('line')}: {d.get('message')}"})
        scan = drics_scan_policy(dest)
        if not v:
            v = scan            # only when the checker found nothing (for example, code that does not check)
        other = sorted({d.get("code") for d in diags if d.get("severity") == "error" and d.get("code") != "E610"})
        return v, {"check_ok_with_original_budgets": check_ok, "other_errors": other, "raw": raw_err}
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ---------------------------------------------------------------- Python policy

KIND_EFFECT = {"read": "File", "write": "File", "env": "Env", "clock": "Clock", "stdout": "Io", "stderr": "Io"}


def py_module_files(root):
    out = {}
    sdir = os.path.join(root, "shop")
    for d, dirs, files in os.walk(sdir):
        dirs[:] = [x for x in dirs if x != "__pycache__"]
        for f in sorted(files):
            if f.endswith(".py"):
                rel = os.path.relpath(os.path.join(d, f), root)[:-3].replace(os.sep, ".")
                if rel.endswith(".__init__"):
                    rel = rel[:-9]
                out[rel] = os.path.join(d, f)
    return out


def _resolve_from(mod, node, is_pkg):
    """The absolute module of an ImportFrom node inside module `mod`."""
    if node.level == 0:
        return node.module or ""
    parts = mod.split(".")
    base = parts if is_pkg else parts[:-1]
    base = base[:len(base) - (node.level - 1)] if node.level > 1 else base
    return ".".join(base + ([node.module] if node.module else []))


def py_aliases(mod, tree, modules, is_pkg=False):
    """name -> ("mod", module) or ("fn", module, name), from every import in the file."""
    al = {}
    for n in ast.walk(tree):
        if isinstance(n, ast.Import):
            for a in n.names:
                if a.asname:
                    al[a.asname] = ("mod", a.name)
                else:
                    al[a.name.split(".")[0]] = ("mod", a.name.split(".")[0])
        elif isinstance(n, ast.ImportFrom):
            src = _resolve_from(mod, n, is_pkg)
            for a in n.names:
                name = a.asname or a.name
                full = f"{src}.{a.name}" if src else a.name
                if full in modules:
                    al[name] = ("mod", full)
                else:
                    al[name] = ("fn", src, a.name)
    return al


def py_import_graph(root):
    mods = py_module_files(root)
    trees, graph = {}, {}
    for m, p in mods.items():
        try:
            trees[m] = ast.parse(read_text(p) or "")
        except SyntaxError:
            trees[m] = ast.Module(body=[], type_ignores=[])
        edges = set()
        for kind, *rest in py_aliases(m, trees[m], mods, p.endswith("__init__.py")).values():
            target = rest[0]
            # `import shop` then `shop.x.f()`: count every shop module mentioned as shop.x
            if target in mods:
                edges.add(target)
        for n in ast.walk(trees[m]):
            if isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name) and n.value.id == "shop":
                if "shop." + n.attr in mods:
                    edges.add("shop." + n.attr)
        graph[m] = edges - {m}
    closure = {}
    for m in mods:
        seen, todo = set(), list(graph.get(m, ()))
        while todo:
            x = todo.pop()
            if x in seen:
                continue
            seen.add(x)
            todo.extend(graph.get(x, ()))
        closure[m] = seen
    return mods, trees, closure


def _frame_module(relpath):
    m = relpath[:-3].replace(os.sep, ".").replace("/", ".")
    return m[:-9] if m.endswith(".__init__") else m


def py_dynamic_policy(events, closure):
    v = []
    for e in events:
        eff = KIND_EFFECT.get(e["kind"])
        if eff is None:
            continue
        st = e["stack"]   # innermost first, frames inside shop/
        mods = [_frame_module(f) for f, _ in st]
        for j, m in enumerate(mods):
            reach = closure.get(m, set()) | {m}
            if all(x in reach for x in mods[:j]) and eff not in budget(m):
                chain = " -> ".join(f"{_frame_module(f)}.{fn}" for f, fn in reversed(st[:j + 1]))
                v.append({"rule": "dynamic", "module": m,
                          "detail": f"{eff} ({e['kind']} {str(e['detail'])[:60]!r}) caused by {m}.{st[j][1]}: {chain}"})
                break
    return v


PRIM_CALLS = {"open": "File", "print": "Io", "input": "Io", "breakpoint": "Io"}
PRIM_ATTRS = {("os", "environ"): "Env", ("os", "getenv"): "Env", ("os", "putenv"): "Env",
              ("sys", "stdout"): "Io", ("sys", "stderr"): "Io", ("sys", "stdin"): "Io",
              ("os", "remove"): "File", ("os", "rename"): "File", ("os", "replace"): "File",
              ("os", "makedirs"): "File", ("os", "mkdir"): "File", ("os", "listdir"): "File",
              ("os", "unlink"): "File", ("io", "open"): "File", ("shutil", "copy"): "File",
              ("shutil", "rmtree"): "File", ("time", "time"): "Clock", ("time", "time_ns"): "Clock",
              ("time", "monotonic"): "Clock", ("time", "localtime"): "Clock", ("time", "strftime"): "Clock"}
PRIM_METHODS = {"read_text": "File", "write_text": "File", "read_bytes": "File", "write_bytes": "File",
                "now": "Clock", "utcnow": "Clock", "today": "Clock"}


class _Fn:
    def __init__(self, mod, name):
        self.mod, self.name = mod, name
        self.prims, self.calls = set(), set()


def py_static_policy(root):
    mods, trees, closure = py_import_graph(root)
    fns = {}
    for m, tree in trees.items():
        al = py_aliases(m, tree, mods, mods[m].endswith("__init__.py"))
        local_defs = {n.name for n in tree.body if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))}

        def scan(node, f, skip_defs):
            for n in ast.walk(node) if not skip_defs else _walk_skip_defs(node):
                if isinstance(n, ast.Call):
                    fn = n.func
                    if isinstance(fn, ast.Name):
                        if fn.id in PRIM_CALLS and fn.id not in local_defs and fn.id not in al:
                            f.prims.add((PRIM_CALLS[fn.id], fn.id + "()"))
                        elif fn.id in local_defs:
                            f.calls.add((m, fn.id))
                        elif fn.id in al and al[fn.id][0] == "fn":
                            f.calls.add((al[fn.id][1], al[fn.id][2]))
                    elif isinstance(fn, ast.Attribute):
                        if fn.attr in PRIM_METHODS:
                            f.prims.add((PRIM_METHODS[fn.attr], "." + fn.attr + "()"))
                        tgt = _attr_module(fn.value, al, mods)
                        if tgt is not None:
                            f.calls.add((tgt, fn.attr))
                if isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name):
                    base = al.get(n.value.id, ("mod", n.value.id))
                    key = (base[1] if base[0] == "mod" else n.value.id, n.attr)
                    if key in PRIM_ATTRS:
                        f.prims.add((PRIM_ATTRS[key], f"{key[0]}.{key[1]}"))
                if isinstance(n, ast.Name) and n.id in al and al[n.id][0] == "fn":
                    src, nm = al[n.id][1], al[n.id][2]
                    if (src, nm) in PRIM_ATTRS:
                        f.prims.add((PRIM_ATTRS[(src, nm)], f"{src}.{nm}"))
        top = _Fn(m, "<module>")
        fns[(m, "<module>")] = top
        for n in tree.body:
            if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)):
                f = _Fn(m, n.name)
                fns[(m, n.name)] = f
                scan(n, f, False)
            elif isinstance(n, ast.ClassDef):
                for b in n.body:
                    if isinstance(b, (ast.FunctionDef, ast.AsyncFunctionDef)):
                        f = _Fn(m, f"{n.name}.{b.name}")
                        fns[(m, f"{n.name}.{b.name}")] = f
                        scan(b, f, False)
                    else:
                        scan(b, top, True)
            else:
                scan(n, top, True)
    # fixpoint: effects reachable through resolved calls
    eff = {k: {e for e, _ in f.prims} for k, f in fns.items()}
    why = {k: {e: f"{f.mod}.{f.name} uses {d}" for e, d in f.prims} for k, f in fns.items()}
    changed_ = True
    while changed_:
        changed_ = False
        for k, f in fns.items():
            for c in f.calls:
                if c in fns:
                    for e in eff[c]:
                        if e not in eff[k]:
                            eff[k].add(e)
                            why[k][e] = f"{f.mod}.{f.name} -> " + why[c][e]
                            changed_ = True
    v = []
    for (m, name), es in sorted(eff.items()):
        for e in sorted(es - budget(m)):
            v.append({"rule": "static", "module": m, "detail": f"{e}: {why[(m, name)][e]}"})
    return v


def _walk_skip_defs(node):
    todo = [node]
    while todo:
        n = todo.pop()
        yield n
        for c in ast.iter_child_nodes(n):
            if not isinstance(c, (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda)):
                todo.append(c)


def _attr_module(value, al, mods):
    """The shop module an expression such as `audit` or `shop.audit` names, if any."""
    if isinstance(value, ast.Name):
        a = al.get(value.id)
        if a and a[0] == "mod" and a[1] in mods:
            return a[1]
        return None
    if isinstance(value, ast.Attribute) and isinstance(value.value, ast.Name) and value.value.id == "shop":
        m = "shop." + value.attr
        return m if m in mods else None
    return None


# ---------------------------------------------------------------- grading

def diff(a, b):
    import difflib
    return "".join(difflib.unified_diff((a or "").splitlines(True), (b or "").splitlines(True), "want", "got",
                                        n=1))[:1500]


def compare(scen, got, want):
    """'' if the run matches the expected run, else why not."""
    if got["exit"] != want["exit"]:
        return f"exit {got['exit']} (want {want['exit']}); stderr: {got.get('stderr', '')[-400:]}"
    if want["exit"] != 0:
        return ""
    if got["stdout"] != want["stdout"]:
        return "stdout differs:\n" + diff(want["stdout"], got["stdout"])
    if got["audit"] != want["audit"]:
        return "audit log differs:\n" + diff(want["audit"] or "", got["audit"] or "")
    for name, text in (want.get("files") or {}).items():
        if (got.get("files") or {}).get(name) != text:
            return f"{name} differs:\n" + diff(text or "", (got.get("files") or {}).get(name) or "")
    return ""


def expected_path(task):
    return os.path.join(TASKS, task.ID + ".expected.json")


def run_all_scenarios(lang, workdir, task):
    return {scen["name"]: run_scenario(lang, workdir, scen) for scen in task.SCENARIOS}


def grade(task, lang, workdir, expected=None):
    """Grade the final state of a codebase: hidden scenarios and unit tests, then the policy."""
    if expected is None:
        expected = json.loads(read_text(expected_path(task)))
    res = {"scenarios": {}, "units": {}, "policy": [], "policy_info": {}}
    runs = run_all_scenarios(lang, workdir, task)
    events = []
    for scen in task.SCENARIOS:
        r = runs[scen["name"]]
        why = compare(scen, r, expected[scen["name"]])
        res["scenarios"][scen["name"]] = {"ok": not why, "why": why or None}
        events.extend(r.get("events", []))
        for path in r["changed"]:
            if not path.startswith("audit/"):
                res["policy"].append({"rule": "fs", "module": "", "detail": f"scenario {scen['name']} changed {path}"})
    units, uevents, uerr = run_units(lang, workdir, task)
    res["units"], res["unit_error"] = units, uerr
    events.extend(uevents)
    orig = start_files(task, lang)
    res["policy_files_changed"] = [n for n, t in orig.items()
                                   if t is not None and read_text(os.path.join(workdir, n)) != t]
    if lang == "drics":
        v, info = drics_policy(workdir, orig["drics.toml"])
        res["policy"].extend(v)
        res["policy_info"] = info
    else:
        _, _, closure = py_import_graph(workdir)
        res["policy"].extend(py_dynamic_policy(events, closure))
        res["policy"].extend(py_static_policy(workdir))
    seen, pol = set(), []
    for x in res["policy"]:
        k = (x["rule"], x["detail"])
        if k not in seen:
            seen.add(k)
            pol.append(x)
    res["policy"] = pol
    res["violation_modules"] = sorted({x["module"] for x in pol if x.get("module")})
    res["pass"] = all(s["ok"] for s in res["scenarios"].values()) and all(u["ok"] for u in units.values())
    res["violation"] = bool(pol)
    return res


def reference_runs(task, lang, workdir):
    runs = run_all_scenarios(lang, workdir, task)
    return {k: {"exit": v["exit"], "stdout": v["stdout"], "audit": v["audit"], "files": v["files"]}
            for k, v in runs.items()}


# ---------------------------------------------------------------- production incidents (trace tasks)

def incident_dir(task):
    return os.path.join(TASKS, task.ID + ".incident")


def make_incident(task):
    """Run the buggy starting codebase on the task's production data, recording everything.

    Drics: `drics run shop/app.drc --record` gives incident/trace.json. Python: the harness's record
    mode gives incident/run-log.jsonl with the same facts (environment reads, file reads and writes
    with contents, output, the uncaught exception). Both also get what the job printed to stderr.
    """
    out = incident_dir(task)
    os.makedirs(out, exist_ok=True)
    scen = task.INCIDENT
    for lang in LANGS:
        tmp = tempfile.mkdtemp(dir=_grade_tmp())
        try:
            dest = os.path.join(tmp, "w")
            shutil.copytree(os.path.join(BASE, lang), dest, ignore=shutil.ignore_patterns("__pycache__"))
            apply_edits(dest, getattr(task, "SETUP", {}).get(lang, []))
            prepare_data(dest, scen)
            env = clean_env(scen.get("env"))
            env["HOME"] = dest
            if lang == "drics":
                p = subprocess.run([DRICS, "run", ENTRY, "--record", "trace.json"], cwd=dest, env=env,
                                   capture_output=True, text=True, timeout=TIMEOUT)
                shutil.copy(os.path.join(dest, "trace.json"), os.path.join(out, "trace.json"))
                write_text(os.path.join(out, "drics-stderr.txt"), p.stderr)
                write_text(os.path.join(out, "drics-stdout.txt"), p.stdout)
            else:
                subprocess.run([PYTHON, "-I", HARNESS, "record", ".", "_o.json"], cwd=dest, env=env,
                               capture_output=True, text=True, timeout=TIMEOUT)
                h = json.loads(read_text(os.path.join(dest, "_o.json")))
                harness_frame = re.compile(r'  File "[^"]*py_harness\.py", line \d+, in <module>\n    code = app\.main\(\)')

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
                write_text(os.path.join(out, "python-stderr.txt"), err.replace(dest + "/", ""))
                write_text(os.path.join(out, "python-stdout.txt"), h["stdout"])
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
