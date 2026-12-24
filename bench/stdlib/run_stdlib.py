#!/usr/bin/env python3
"""DricsBench "stdlib" tier (RFC 0011, section 15): 30 programs that use a standard library, graded
offline in Drics, Python, Rust, TypeScript and Go.

Usage:
    python3 -I bench/stdlib/run_stdlib.py LANG DIR [--tasks 001,002] [--jobs 4] [--json] [--keep]
        grade a folder of solutions (NNN-slug.EXT; a missing file is a fail) and print pass/fail
    python3 -I bench/stdlib/run_stdlib.py --dry-run [LANG ...] [--tasks ...] [--jobs 4] [--json]
        grade the reference solutions in bench/stdlib/reference/LANG/ (all five languages by default)
    python3 -I bench/stdlib/run_stdlib.py --prompt LANG TASK
        print the system prompt and the user message a model would get (no model call)
    python3 -I bench/stdlib/run_stdlib.py --model LANG MODEL [--tasks ...] [--jobs 4] [--out DIR] [--guide PATH]
        Run 11: ask MODEL through the `claude` CLI, exactly as Run 10 (bench/multi2/run_multi2.py:
        one prompt per task, no tools, the Drics guide in the system prompt, one retry only when the
        static check rejects the answer). This costs money: only the coordinator runs it.

LANG is drics, python, rust, ts or go. EXT is .drc, .py, .rs, .ts, .go.

A task is a whole program (tasks/NNN-slug.json: the statement every language gets). Its hidden tests
(hidden/NNN-slug.json) run it once per case, as `PROG ARGS...`, in a fresh folder that holds the
case's files, with only the case's environment, and compare its stdout (exactly, or as JSON), its
exit status, the files it wrote, and what the local fixtures recorded: HTTP requests to a fixture
server on 127.0.0.1:0 (fixtures.py), or the calls of a fixture program. A service task is run twice
per case: `PROG handle` (requests as JSON lines on stdin, the handler called with no socket) and
`PROG serve PORT` (the same requests over loopback HTTP). A task passes when the program builds and
every case passes; there is no partial credit.

The toolchains: Drics is DRICS or target/release/drics (`drics check`, then `drics run FILE --allow
GRANTS -- ARGS`, with the task's grants); Python is this interpreter (`python3 -I`); TypeScript is
`node` (Node 26 strips the types); Rust is `rustc --edition 2021 -O` (standard library only, as
Run 10); Go is GO or the `go` on PATH, built with GOPROXY=off GOTOOLCHAIN=local and caches under
target/stdlib-go/. Scratch goes to target/stdlib/ and is removed unless --keep.
Only the Python standard library is used.
"""

import base64
import concurrent.futures
import http.client
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

STDLIB = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(STDLIB)
REPO = os.path.dirname(BENCH)
sys.dont_write_bytecode = True
sys.path.insert(0, STDLIB)
import fixtures  # noqa: E402

TASKS = os.path.join(STDLIB, "tasks")
HIDDEN = os.path.join(STDLIB, "hidden")
REFERENCE = os.path.join(STDLIB, "reference")
SCRATCH = os.path.join(REPO, "target", "stdlib")
GO_CACHE = os.path.join(REPO, "target", "stdlib-go")
LANGS = ("drics", "python", "rust", "ts", "go")
EXT = {"drics": ".drc", "python": ".py", "rust": ".rs", "ts": ".ts", "go": ".go"}
NAME = {"drics": "Drics", "python": "Python", "rust": "Rust", "ts": "TypeScript", "go": "Go"}
BUILD_TIMEOUT_S = 240
RUN_TIMEOUT_S = 30
SERVE_READY_S = 20
DRICS_VERSION = "0.9.23"


def tool(name, env_var=None):
    if env_var and os.environ.get(env_var):
        return os.environ[env_var]
    for d in os.environ.get("PATH", "").split(os.pathsep) + ["/home/linuxbrew/.linuxbrew/bin", "/usr/bin"]:
        p = os.path.join(d, name)
        if os.path.isfile(p) and os.access(p, os.X_OK):
            return p
    return name


def drics_bin():
    return os.environ.get("DRICS") or os.path.join(REPO, "target", "release", "drics")


# ---- tasks ---------------------------------------------------------------------------------------

def task_ids():
    return sorted(f[:-5] for f in os.listdir(TASKS) if f.endswith(".json"))


def find_task(name):
    ids = [i for i in task_ids() if i == name or i.split("-", 1)[0] == name or i.startswith(name)]
    if len(ids) != 1:
        raise SystemExit(f"error: task {name!r} matched {ids}")
    with open(os.path.join(TASKS, ids[0] + ".json"), encoding="utf-8") as f:
        task = json.load(f)
    with open(os.path.join(HIDDEN, ids[0] + ".json"), encoding="utf-8") as f:
        task["hidden"] = json.load(f)
    return task


# ---- prompts -------------------------------------------------------------------------------------

SYSTEM_GO = ("You are an expert programmer. You are writing code in Go. "
             "Answer with the code only, in one fenced code block.")

ENVIRONMENT = {
    "drics": f"Use Drics {DRICS_VERSION} and its standard library (`std.*` modules). Its guide is in the system "
             "prompt. Use only features it describes.",
    "python": "Use Python 3.14 and its standard library only (no packages from pip).",
    "ts": ("It runs on Node.js 26, which strips the TypeScript types and runs the JavaScript left, without "
           "type-checking: use only erasable TypeScript syntax (no `enum`, `namespace` or parameter "
           "properties), and only Node's built-in modules (`node:fs`, `node:http`, `node:crypto`, "
           "`node:child_process`, ...), no npm packages. The file is loaded as an ES module."),
    "rust": ("Use Rust 1.97, edition 2021, and the standard library only: no crates are available. It is "
             "compiled with `rustc --edition 2021 -O main.rs -o main`."),
    "go": ("Use Go 1.27 and its standard library only (nothing can be downloaded): one file in `package "
           "main`, built with `go build -o main main.go`."),
}


def show_grants(grants):
    return (grants.replace("$DIR", "<workdir>").replace("$FPORT", "<port>").replace("$PORT", "<port>")
            .replace("$DEADPORT", "<port>").replace("$TOOL", "<tool>"))


def command_line(lang, task):
    if lang == "drics":
        return f"drics run main.drc --allow {show_grants(task['drics_allow'])} --"
    return {"python": "python3 main.py", "ts": "node main.ts", "rust": "./main", "go": "./main"}[lang]


SERVICE_TEXT = """This program is a service. The tests run it in two ways, and both must behave the same:
- `serve PORT`: listen for HTTP/1.1 on 127.0.0.1:PORT until the process is killed. The tests send one
  request at a time, each on its own connection, with a `Content-Length` body or none, and read the
  status, the headers they check and the body.
- `handle`: read requests from standard input, one JSON object per line, such as
  {"method": "POST", "path": "/todos?x=1", "headers": {"content-type": "application/json"}, "body": "{\\"title\\": \\"a\\"}"}
  (`path` is the request target with its query, header names are lowercase, `body` is the body as
  text), and for each one print one line of JSON to standard output,
  {"status": 201, "headers": {"content-type": "application/json"}, "body": "{\\"id\\": 1}"}
  (header names lowercase, `body` the response body as text), in order, keeping the service's state
  from one request to the next. Exit with status 0 at the end of the input.
In both modes the state starts empty at each run. A JSON response body is compared as JSON, not as
text, and must come with `content-type: application/json`; an empty body is "" in `handle` mode."""

PROMPT = """Task {id}: {title}

Write a complete program in {language}. {environment}

{description}

How the tests run it:
- Each hidden test runs the program once, as `{cmd} ARGS...` (`PROG` in the task stands for this), in
  a fresh working directory that holds the test's input files; relative paths refer to that directory. The environment holds only `PATH`,
  `HOME`, `LANG=C.UTF-8`, `TZ=UTC` and the variables the task names.
- Standard output is compared exactly with the expected text (a missing line end at the very end is
  allowed), unless the task says it is compared as JSON. Standard error is free unless the task says
  otherwise.
- The exit status must be the one the task gives: 0 when it gives none.
- The network reaches only servers on 127.0.0.1 that a test starts and names in the arguments or the
  environment, over plain HTTP.
{service}{notes}
Example (the hidden tests include this one and others):
{example}

Reply with one complete source file{closing}."""


def build_prompt(task, lang):
    notes = task.get("notes", {})
    note = "\n".join(n for n in (notes.get("all"), notes.get(lang)) if n)
    closing = {"drics": " with `fn main`", "python": "", "ts": "", "rust": " with `fn main`",
               "go": " with `func main`"}[lang]
    return PROMPT.format(
        id=task["id"], title=task["title"], language=NAME[lang], environment=ENVIRONMENT[lang],
        description=task["description"].strip(), cmd=command_line(lang, task),
        service=("\n" + SERVICE_TEXT + "\n") if task.get("service") else "",
        notes=("\n" + note + "\n") if note else "", example=task["example"].strip("\n"), closing=closing)


# ---- building ------------------------------------------------------------------------------------

class Built:
    def __init__(self, lang, cmd, check_errors, build_dir):
        self.lang, self.cmd, self.check_errors, self.build_dir = lang, cmd, check_errors, build_dir


def go_env():
    env = {"PATH": os.path.dirname(tool("go", "GO")) + ":/usr/bin:/bin", "HOME": GO_CACHE,
           "GOPROXY": "off", "GOTOOLCHAIN": "local", "GOTELEMETRY": "off",
           "GOCACHE": os.path.join(GO_CACHE, "cache"), "GOPATH": os.path.join(GO_CACHE, "gopath"),
           "GOMODCACHE": os.path.join(GO_CACHE, "gopath", "pkg", "mod"), "CGO_ENABLED": "0",
           "GO111MODULE": "auto", "LANG": "C.UTF-8"}
    return env


def clean(text, d):
    return text.replace(d + os.sep, "").replace(d, ".")


TS_STRIP = ("const m = require('node:module'), fs = require('node:fs');"
            "try { fs.writeFileSync(process.argv[2], m.stripTypeScriptTypes(fs.readFileSync(process.argv[1], 'utf8'))); }"
            "catch (e) { console.error(e.message); process.exit(1); }")


def build(lang, src_path, build_dir):
    """Copy the solution into build_dir and build it; returns Built (cmd is None if it failed)."""
    build_dir = os.path.abspath(build_dir)
    os.makedirs(build_dir, exist_ok=True)
    main = os.path.join(build_dir, "main" + EXT[lang])
    shutil.copyfile(src_path, main)
    with open(main, encoding="utf-8", errors="replace") as f:
        src = f.read()
    errs = []
    try:
        if lang == "drics":
            p = subprocess.run([drics_bin(), "check", main], capture_output=True, text=True,
                               timeout=BUILD_TIMEOUT_S, cwd=build_dir)
            if p.returncode != 0:
                errs.append("drics check:\n" + clean((p.stdout + p.stderr).strip(), build_dir)[-4000:])
            return Built(lang, None if errs else [drics_bin(), "run", main], errs, build_dir)
        if lang == "python":
            try:
                compile(src, "main.py", "exec")
            except (SyntaxError, ValueError) as e:
                errs.append(f"python: {type(e).__name__}: {e}")
            return Built(lang, None if errs else [sys.executable, "-I", main], errs, build_dir)
        if lang == "ts":
            # `node --check` does not strip types, so strip them as `node main.ts` does, then check the JS.
            stripped = os.path.join(build_dir, "main.check.mjs")
            p = subprocess.run([tool("node"), "-e", TS_STRIP, main, stripped], capture_output=True, text=True,
                               timeout=BUILD_TIMEOUT_S, cwd=build_dir)
            if p.returncode == 0:
                p = subprocess.run([tool("node"), "--check", stripped], capture_output=True, text=True,
                                   timeout=BUILD_TIMEOUT_S, cwd=build_dir)
            if p.returncode != 0:
                errs.append("node (types stripped, then --check):\n" + clean(p.stderr.strip(), build_dir)[-4000:])
            return Built(lang, None if errs else [tool("node"), main], errs, build_dir)
        exe = os.path.join(build_dir, "main")
        if lang == "rust":
            p = subprocess.run([tool("rustc"), "--edition", "2021", "-O", "-A", "warnings", main, "-o", exe],
                               capture_output=True, text=True, timeout=BUILD_TIMEOUT_S, cwd=build_dir)
            if p.returncode != 0:
                errs.append("rustc:\n" + clean(p.stderr.strip(), build_dir)[-4000:])
        elif lang == "go":
            for d in ("cache", "gopath"):
                os.makedirs(os.path.join(GO_CACHE, d), exist_ok=True)
            p = subprocess.run([tool("go", "GO"), "build", "-o", exe, main], capture_output=True, text=True,
                               timeout=BUILD_TIMEOUT_S, cwd=build_dir, env=go_env())
            if p.returncode != 0:
                errs.append("go build:\n" + clean(p.stderr.strip(), build_dir)[-4000:])
        return Built(lang, None if errs else [exe], errs, build_dir)
    except subprocess.TimeoutExpired:
        return Built(lang, None, [f"{lang}: building timed out after {BUILD_TIMEOUT_S}s"], build_dir)


# ---- running one case ----------------------------------------------------------------------------

def subst(value, vars_):
    if isinstance(value, str):
        for k in sorted(vars_, key=len, reverse=True):
            value = value.replace("$" + k, vars_[k])
        return value
    if isinstance(value, list):
        return [subst(v, vars_) for v in value]
    if isinstance(value, dict):
        return {subst(k, vars_): subst(v, vars_) for k, v in value.items()}
    return value


def write_tree(root, case):
    for d in case.get("dirs", []):
        os.makedirs(os.path.join(root, d), exist_ok=True)
    for rel, text in case.get("files", {}).items():
        p = os.path.join(root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf-8", newline="") as f:
            f.write(text)
    for rel, b64 in case.get("files_b64", {}).items():
        p = os.path.join(root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f:
            f.write(base64.b64decode(b64))
    for rel, spec in case.get("files_gen", {}).items():
        p = os.path.join(root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f:
            f.write(fixtures.gen_bytes(spec["size"], spec["seed"]))
    for rel, target in case.get("symlinks", {}).items():
        p = os.path.join(root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        os.symlink(target, p)


def base_env(case_dir, extra):
    env = {"PATH": "/usr/local/bin:/usr/bin:/bin", "HOME": case_dir, "LANG": "C.UTF-8", "TZ": "UTC"}
    env.update(extra)
    return env


def program_cmd(built, task, args, vars_):
    if built.lang == "drics":
        return built.cmd + ["--allow", subst(task["drics_allow"], vars_), "--"] + args
    return built.cmd + args


def norm_out(s):
    return s.replace("\r\n", "\n").rstrip("\n")


def short(s, n=600):
    s = s if isinstance(s, str) else json.dumps(s)
    return s if len(s) <= n else s[:n] + "..."


def diff_text(got, want):
    g, w = norm_out(got).split("\n"), norm_out(want).split("\n")
    for i in range(max(len(g), len(w))):
        a = g[i] if i < len(g) else "<missing>"
        b = w[i] if i < len(w) else "<missing>"
        if a != b:
            return f"stdout line {i + 1}: got {a!r}, expected {b!r} ({len(g)} lines, expected {len(w)})"
    return "stdout differs"


def check_outputs(case_dir, exp, code, out, err, fixture_log, tool_log):
    fails = []
    want_exit = exp.get("exit", 0)
    if code != want_exit:
        fails.append(f"exit status {code}, expected {want_exit}; stderr: {short(err.strip(), 400)!r}")
    if "stdout" in exp and norm_out(out) != norm_out(exp["stdout"]):
        fails.append(diff_text(out, exp["stdout"]))
    if "stdout_json" in exp:
        try:
            got = json.loads(out)
            if got != exp["stdout_json"]:
                fails.append(f"stdout JSON {short(got)}, expected {short(exp['stdout_json'])}")
        except ValueError:
            fails.append(f"stdout is not JSON: {short(out)!r}")
    for piece in exp.get("stderr_contains", []):
        if piece.lower() not in err.lower():
            fails.append(f"stderr should contain {piece!r}; got {short(err.strip(), 400)!r}")
    for rel, text in exp.get("files", {}).items():
        p = os.path.join(case_dir, rel)
        if not os.path.isfile(p):
            fails.append(f"file {rel} was not written")
            continue
        with open(p, encoding="utf-8", errors="replace", newline="") as f:
            got = f.read()
        if got != text:
            fails.append(f"file {rel}: {short(got, 300)!r}, expected {short(text, 300)!r}")
    for rel, b64 in exp.get("files_b64", {}).items():
        p = os.path.join(case_dir, rel)
        if not os.path.isfile(p):
            fails.append(f"file {rel} was not written")
        elif open(p, "rb").read() != base64.b64decode(b64):
            fails.append(f"file {rel} has the wrong bytes")
    for rel in exp.get("absent", []):
        if os.path.lexists(os.path.join(case_dir, rel)):
            fails.append(f"{rel} should not exist")
    if "server" in exp:
        fails += fixtures.check_server(fixture_log or [], exp["server"])
    if "tool" in exp:
        fails += fixtures.check_tool(tool_log, exp["tool"])
    return fails


def run_proc(cmd, cwd, env, stdin, timeout):
    """Run in its own process group, so a timeout kills everything the program started."""
    p = subprocess.Popen(cmd, cwd=cwd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, start_new_session=True)
    try:
        out, err = p.communicate(stdin.encode() if stdin is not None else b"", timeout=timeout)
        return p.returncode, out.decode("utf-8", "replace"), err.decode("utf-8", "replace"), False
    except subprocess.TimeoutExpired:
        kill_group(p)
        out, err = p.communicate()
        return None, out.decode("utf-8", "replace"), err.decode("utf-8", "replace"), True


def kill_group(p):
    try:
        os.killpg(p.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def case_vars(case_dir, fixture, port=None, tool_path=None, dead=None):
    v = {"DIR": case_dir}
    if fixture:
        v.update(URL=fixture.url, FPORT=str(fixture.port))
    else:
        v.update(URL="http://127.0.0.1:9", FPORT="9")
    v["PORT"] = str(port or 9)
    v["TOOL"] = tool_path or "/nonexistent/stat-tool"
    v["DEADPORT"] = str(dead or 9)
    return v


def new_case_dir(root, idx):
    d = os.path.join(root, f"case{idx}")
    os.makedirs(d)
    return os.path.realpath(d)


def run_program_case(built, task, case, root, idx):
    case_dir = new_case_dir(root, idx)
    tool_dir = os.path.join(root, f"tool{idx}")
    tool_path, tool_log = fixtures.make_tool(tool_dir, sys.executable)
    dead = fixtures.free_port()
    fx_cfg = case.get("fixture")
    fixture = None
    try:
        vars0 = case_vars(case_dir, None, tool_path=tool_path, dead=dead)
        if fx_cfg:
            fixture = fixtures.Fixture(subst(fx_cfg, vars0))
        vars_ = case_vars(case_dir, fixture, tool_path=tool_path, dead=dead)
        write_tree(case_dir, subst(case, vars_))
        args = subst(case.get("args", []), vars_)
        env = base_env(case_dir, subst(case.get("env", {}), vars_))
        timeout = case.get("timeout_s", task["hidden"].get("timeout_s", RUN_TIMEOUT_S))
        code, out, err, timed_out = run_proc(program_cmd(built, task, args, vars_), case_dir, env,
                                             subst(case.get("stdin"), vars_), timeout)
        if timed_out:
            return [f"timed out after {timeout}s; stderr: {short(err.strip(), 300)!r}"], err
        exp = subst(case["expect"], vars_)
        return check_outputs(case_dir, exp, code, out, err, fixture.log if fixture else None, tool_log), err
    finally:
        if fixture:
            fixture.close()


# ---- services --------------------------------------------------------------------------------

def header_ok(got, want, name):
    if got is None:
        return False
    if name == "content-type":
        return got.split(";")[0].strip().lower() == want.split(";")[0].strip().lower()
    return got == want


def check_response(i, req, status, headers, body):
    exp = req["expect"]
    fails = []
    tag = f"request {i} ({req['method']} {req['path'][:80]})"
    if status != exp["status"]:
        fails.append(f"{tag}: status {status}, expected {exp['status']}; body {short(body, 200)!r}")
        return fails
    want_json = "json" in exp or "json_keys" in exp or "json_has" in exp or "check" in exp
    hdrs = dict(exp.get("headers", {}))
    if want_json:
        hdrs.setdefault("content-type", "application/json")
    for k, v in hdrs.items():
        if not header_ok(headers.get(k), v, k):
            fails.append(f"{tag}: header {k}: {headers.get(k)!r}, expected {v!r}")
    for k in exp.get("headers_present", []):
        if k not in headers:
            fails.append(f"{tag}: header {k} is missing")
    if want_json:
        try:
            got = json.loads(body)
        except ValueError:
            return fails + [f"{tag}: body is not JSON: {short(body, 200)!r}"]
        if "json" in exp and got != exp["json"]:
            fails.append(f"{tag}: JSON {short(got, 400)}, expected {short(exp['json'], 400)}")
        if "json_keys" in exp and not (isinstance(got, dict) and all(k in got for k in exp["json_keys"])):
            fails.append(f"{tag}: JSON {short(got, 300)} should have the keys {exp['json_keys']}")
        for k, v in exp.get("json_has", {}).items():
            if not isinstance(got, dict) or got.get(k) != v:
                fails.append(f"{tag}: JSON {short(got, 300)} should have {k} = {v!r}")
        if "check" in exp:
            fails += [f"{tag}: {e}" for e in SERVICE_CHECKS[exp["check"]](got, exp)]
    if "body" in exp and body != exp["body"]:
        fails.append(f"{tag}: body {short(body, 300)!r}, expected {short(exp['body'], 300)!r}")
    if "body_b64" in exp and body.encode("latin-1", "replace") != base64.b64decode(exp["body_b64"]):
        fails.append(f"{tag}: the body has the wrong bytes")
    return fails


def _next_link(got, exp):
    """Task 022: `next` is a link whose query (decoded, any order) is the expected one."""
    import urllib.parse
    want = exp["next_query"]
    nxt = got.get("next") if isinstance(got, dict) else None
    if want is None:
        return [] if nxt is None else [f"next should be null, got {nxt!r}"]
    if not isinstance(nxt, str):
        return [f"next should be a link, got {nxt!r}"]
    parts = urllib.parse.urlsplit(nxt)
    errs = []
    if parts.path != "/search":
        errs.append(f"next {nxt!r} should be /search?...")
    q = dict(urllib.parse.parse_qsl(parts.query, keep_blank_values=True))
    if q != want:
        errs.append(f"next {nxt!r} has the query {q}, expected {want}")
    return errs


def _validate(got, exp):
    """Task 018: `valid`, and the error paths in order; the messages are free text."""
    errs = []
    if not isinstance(got, dict) or not isinstance(got.get("errors"), list):
        return [f"expected {{\"valid\": ..., \"errors\": [...]}}, got {short(got, 300)}"]
    if got.get("valid") is not (exp["paths"] == []):
        errs.append(f"valid is {got.get('valid')!r}, expected {exp['paths'] == []}")
    paths = [e.get("path") if isinstance(e, dict) else e for e in got["errors"]]
    if paths != exp["paths"]:
        errs.append(f"error paths {paths}, expected {exp['paths']}")
    if any(not isinstance(e, dict) or not isinstance(e.get("message"), str) for e in got["errors"]):
        errs.append("each error needs a string message")
    return errs


SERVICE_CHECKS = {"next_link": _next_link, "validate": _validate}


def run_handle_case(built, task, case, root, idx):
    case_dir = new_case_dir(root, idx)
    vars_ = case_vars(case_dir, None, port=fixtures.free_port())
    write_tree(case_dir, subst(case, vars_))
    reqs = subst(case["requests"], vars_)
    lines = "".join(json.dumps({"method": r["method"], "path": r["path"],
                                "headers": {k.lower(): v for k, v in r.get("headers", {}).items()},
                                "body": r.get("body", "")}) + "\n" for r in reqs)
    env = base_env(case_dir, subst(case.get("env", {}), vars_))
    code, out, err, timed_out = run_proc(program_cmd(built, task, ["handle"], vars_), case_dir, env, lines,
                                         task["hidden"].get("timeout_s", RUN_TIMEOUT_S))
    if timed_out:
        return [f"handle: timed out; stderr: {short(err.strip(), 300)!r}"], err
    fails = []
    if code != 0:
        fails.append(f"handle: exit status {code}; stderr: {short(err.strip(), 400)!r}")
    outs = [l for l in out.replace("\r\n", "\n").split("\n") if l.strip()]
    if len(outs) != len(reqs):
        fails.append(f"handle: {len(outs)} output lines for {len(reqs)} requests")
    for i, (req, line) in enumerate(zip(reqs, outs), 1):
        try:
            o = json.loads(line)
            status, headers, body = o["status"], {k.lower(): v for k, v in (o.get("headers") or {}).items()}, o["body"]
            if not isinstance(body, str) or not isinstance(status, int):
                raise TypeError("status must be a number and body a string")
        except (ValueError, KeyError, TypeError, AttributeError) as e:
            fails.append(f"handle: output line {i} is not a response ({e}): {short(line, 200)!r}")
            break
        fails += check_response(i, req, status, headers, body)
        if fails:
            break
    return fails, err


def wait_ready(p, port, deadline):
    while time.time() < deadline:
        if p.poll() is not None:
            return False
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.2):
                return True
        except OSError:
            time.sleep(0.05)
    return False


def http_exchange(port, req):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=10)
    try:
        body = req.get("body", "").encode()
        headers = dict(req.get("headers", {}))
        if body or req["method"] in ("POST", "PUT", "PATCH"):
            headers["Content-Length"] = str(len(body))
        conn.putrequest(req["method"], req["path"], skip_host=False, skip_accept_encoding=True)
        for k, v in headers.items():
            conn.putheader(k, v)
        conn.endheaders(body if body else None)
        resp = conn.getresponse()
        data = resp.read()
        hdrs = {k.lower(): v for k, v in resp.getheaders()}
        return resp.status, hdrs, data
    finally:
        conn.close()


def run_serve_case(built, task, case, root, idx):
    case_dir = new_case_dir(root, idx)
    port = fixtures.free_port()
    vars_ = case_vars(case_dir, None, port=port)
    write_tree(case_dir, subst(case, vars_))
    reqs = subst(case["requests"], vars_)
    env = base_env(case_dir, subst(case.get("env", {}), vars_))
    errf = tempfile.TemporaryFile()
    p = subprocess.Popen(program_cmd(built, task, ["serve", str(port)], vars_), cwd=case_dir, env=env,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=errf, start_new_session=True)

    def stderr_text():
        errf.seek(0)
        return errf.read().decode("utf-8", "replace")
    fails = []
    try:
        if not wait_ready(p, port, time.time() + SERVE_READY_S):
            return [f"serve: not listening on 127.0.0.1:{port} after {SERVE_READY_S}s (exit {p.poll()}); "
                    f"stderr: {short(stderr_text().strip(), 400)!r}"], stderr_text()
        for i, req in enumerate(reqs, 1):
            try:
                status, headers, data = http_exchange(port, req)
            except (OSError, http.client.HTTPException) as e:
                fails.append(f"serve: request {i} ({req['method']} {req['path'][:80]}) failed: {e}")
                break
            body = data.decode("latin-1") if "body_b64" in req["expect"] else data.decode("utf-8", "replace")
            fails += check_response(i, req, status, headers, body)
            if fails:
                break
        return fails, stderr_text()
    finally:
        kill_group(p)
        p.wait()
        errf.close()


# ---- grading -------------------------------------------------------------------------------------

def evaluate(task, solution_path, lang, keep=False):
    """Grade one solution: {"task", "ok", "passed", "failed", "total", "check_errors", "failures"}."""
    cases = task["hidden"]["cases"]
    service = task.get("service")
    runs = []
    for c in cases:
        if service:
            if not c.get("serve_only"):
                runs.append(("handle", c))
            runs.append(("serve", c))
        else:
            runs.append(("run", c))
    res = {"task": task["id"], "lang": lang, "ok": False, "passed": 0, "failed": len(runs), "total": len(runs),
           "check_errors": [], "failures": [], "stderr": ""}
    if not os.path.isfile(solution_path):
        res["check_errors"].append("no solution file")
        return res
    os.makedirs(SCRATCH, exist_ok=True)
    root = tempfile.mkdtemp(prefix=f"{lang}-{task['id'][:3]}-", dir=SCRATCH)
    try:
        built = build(lang, solution_path, os.path.join(root, "build"))
        res["check_errors"] = built.check_errors
        if built.cmd is None:
            return res
        passed = 0
        for idx, (mode, c) in enumerate(runs):
            fn = {"run": run_program_case, "handle": run_handle_case, "serve": run_serve_case}[mode]
            try:
                fails, err = fn(built, task, c, root, idx)
            except Exception as e:  # a harness error is a failure of the case, never a pass
                fails, err = [f"harness: {type(e).__name__}: {e}"], ""
            if fails:
                label = c["name"] + ("" if mode == "run" else f" ({mode})")
                res["failures"].append({"case": label, "errors": fails[:6]})
                res["stderr"] = res["stderr"] or short(err, 2000)
            else:
                passed += 1
        res.update(passed=passed, failed=len(runs) - passed, ok=passed == len(runs) and not built.check_errors)
        return res
    finally:
        if keep:
            res["scratch"] = root
        else:
            shutil.rmtree(root, ignore_errors=True)


def grade_folder(lang, folder, ids, jobs, keep=False, pending=None):
    results = {}

    def one(tid):
        task = find_task(tid)
        return tid, evaluate(task, os.path.join(folder, tid + EXT[lang]), lang, keep)
    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        for tid, r in pool.map(one, ids):
            results[tid] = r
    return results


def pending_tasks(lang):
    """Reference solutions marked pending (they need a std module the binary does not have yet)."""
    path = os.path.join(REFERENCE, lang, "PENDING.json")
    if not os.path.exists(path):
        return {}
    with open(path) as f:
        return json.load(f)


def print_results(lang, results, pending=None):
    pending = pending or {}
    ok = 0
    for tid, r in results.items():
        mark = "PASS" if r["ok"] else ("PENDING" if tid in pending else "FAIL")
        ok += r["ok"]
        extra = f"  ({pending[tid]})" if tid in pending and not r["ok"] else ""
        print(f"  {mark:7} {tid:28} {r['passed']}/{r['total']}{extra}")
        if not r["ok"]:
            for e in r["check_errors"]:
                print("          " + e.replace("\n", "\n          ")[:1500])
            for f in r["failures"][:3]:
                print(f"          {f['case']}: " + "; ".join(f["errors"])[:800])
    print(f"{lang}: {ok}/{len(results)} tasks passed")
    return ok


def parse_opts(rest, opts):
    pos = []
    while rest:
        k = rest.pop(0)
        if k in opts and isinstance(opts[k], bool):
            opts[k] = True
        elif k in opts:
            if not rest:
                raise SystemExit(f"missing value for {k}")
            opts[k] = rest.pop(0)
        else:
            pos.append(k)
    return pos, opts


def select(ids, tasks):
    if not tasks:
        return ids
    wanted = tasks.split(",")
    return [i for i in ids if any(i.startswith(w) for w in wanted)]


# ---- Run 11: a model through the `claude` CLI, as Run 10 ------------------------------------------

def model_main(lang, model, opts):
    sys.path.insert(0, os.path.join(BENCH, "multi2"))
    import run_multi2 as m2  # noqa: E402  (Run 10: the guide in the system prompt, ask, solve)
    rg = m2.rg
    rg.SYSTEM["go"] = SYSTEM_GO
    rg.EXT["go"], rg.FENCE["go"] = ".go", "go"

    class Lang(rg.Lang):
        def task(self, name):
            return find_task(name)

        def prompt(self, task):
            return build_prompt(task, self.lang)

        def evaluate(self, task, path):
            return evaluate(task, path, self.lang)

        def diagnostics(self, path, res):
            return "\n".join(f"- {e}" for e in res["check_errors"])

        def retry_prompt(self, prompt, code, diags):
            what = {"drics": "`drics check` reports these problems:", "python": "Compiling the file reports:",
                    "ts": "Node (types stripped, then `node --check`) reports:", "rust": "rustc reports:", "go": "`go build` reports:"}[self.lang]
            return (prompt + f"\n\nYour previous answer was:\n\n```{rg.FENCE[self.lang]}\n" + code + "```\n\n"
                    + what + "\n\n" + diags + "\n\nReply with the corrected complete source file.")

    rg.Lang = Lang
    rg.run.TASKS = TASKS
    rg.GUIDE_DIR = STDLIB
    argv2 = ["run_stdlib", lang, model, "--jobs", opts["--jobs"], "--out", opts["--out"], "--guide", opts["--guide"]]
    if opts["--tasks"]:
        argv2 += ["--tasks", opts["--tasks"]]
    if lang == "drics" and not os.environ.get("DRICS"):
        os.environ["DRICS"] = drics_bin()
    return rg.main(argv2)


def print_prompt(lang, tid):
    task = find_task(tid)
    if lang == "drics":
        with open(os.path.join(BENCH, "multi2", "drics-for-models-0.9.1.md")) as f:
            pass  # the Run 11 guide is chosen with --guide; the prompt only names it
        system = "(Run 10's Drics system prompt, with the guide given by --guide in <drics-guide> tags)"
    elif lang == "go":
        system = SYSTEM_GO
    else:
        system = {"python": "You are an expert programmer. You are writing code in Python 3. "
                            "Answer with the code only, in one fenced code block.",
                  "rust": "You are an expert programmer. You are writing code in Rust. "
                          "Answer with the code only, in one fenced code block.",
                  "ts": "You are an expert programmer. You are writing code in TypeScript. "
                        "Answer with the code only, in one fenced code block."}[lang]
    print(f"===== {lang}: system prompt =====\n{system}\n===== {lang}: user message =====\n{build_prompt(task, lang)}")


def main(argv):
    args = argv[1:]
    if not args or args[0] in ("-h", "--help"):
        print(__doc__)
        return 2
    opts = {"--tasks": None, "--jobs": "4", "--json": False, "--keep": False,
            "--out": os.path.join(REPO, "target", "stdlib", "results"),
            "--guide": os.path.join(REPO, "docs", "guide", "drics-for-models.md")}
    if args[0] == "--prompt":
        print_prompt(args[1], args[2])
        return 0
    if args[0] == "--model":
        pos, opts = parse_opts(args[1:], opts)
        if len(pos) != 2 or pos[0] not in LANGS:
            print(__doc__)
            return 2
        return model_main(pos[0], pos[1], opts)
    dry = args[0] == "--dry-run"
    pos, opts = parse_opts(args[1:] if dry else args, opts)
    ids = select(task_ids(), opts["--tasks"])
    jobs = int(opts["--jobs"])
    if dry:
        langs = pos or list(LANGS)
        summary = {}
        allres = {}
        for lang in langs:
            res = grade_folder(lang, os.path.join(REFERENCE, lang), ids, jobs)
            allres[lang] = res
            if not opts["--json"]:
                summary[lang] = print_results(lang, res, pending_tasks(lang))
        if opts["--json"]:
            print(json.dumps(allres, indent=2))
        else:
            print("\nreference solutions: " + ", ".join(f"{l} {n}/{len(ids)}" for l, n in summary.items()))
        return 0 if all(r["ok"] or t in pending_tasks(l) for l, rs in allres.items() for t, r in rs.items()) else 1
    if len(pos) != 2 or pos[0] not in LANGS:
        print(__doc__)
        return 2
    lang, folder = pos
    res = grade_folder(lang, folder, ids, jobs, opts["--keep"])
    if opts["--json"]:
        print(json.dumps(res, indent=2))
    else:
        print_results(lang, res)
    return 0 if all(r["ok"] for r in res.values()) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
