"""Local fixtures for the DricsBench stdlib tier: HTTP servers on 127.0.0.1:0, a fixture program for
the `proc` task, and the checks run on what they recorded.

Everything is offline: a fixture server is started by the harness for one case, on a port the OS
picks, and stopped after it; the solution reaches it through the URL the case passes ($URL, $FPORT).
Only the Python standard library is used.

A server's behaviour is data in the case (`"fixture": {"name": ..., ...}`):

  routes    a list of routes; a request takes the first route whose method, path and (if given)
            query match. A route answers `status`, `headers`, `body` (text) or `body_b64` (bytes),
            after `delay_ms`. `sequence` (a list of such answers) is used one per request, the
            last one repeating. `require_headers` answers 401 {"error": "unauthorized"} when a
            header is missing or different. No route: 404 {"error": "not found"}.
  users     the POST /users service of task 028 (state: the emails already taken).

Each request is logged: method, raw target, path (percent-decoded), query (decoded pairs),
lowercase headers, body, and the time it arrived (monotonic ms).
"""

import base64
import json
import os
import socket
import stat
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


class _Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):  # quiet
        pass

    def _handle(self):
        srv = self.server
        n = int(self.headers.get("content-length") or 0)
        body = self.rfile.read(n) if n else b""
        target = self.path
        parts = urllib.parse.urlsplit(target)
        entry = {
            "method": self.command,
            "target": target,
            "path": urllib.parse.unquote(parts.path),
            "query": urllib.parse.parse_qsl(parts.query, keep_blank_values=True),
            "headers": {k.lower(): v for k, v in self.headers.items()},
            "body": body.decode("utf-8", "replace"),
            "t_ms": time.monotonic() * 1000.0,
        }
        with srv.lock:
            srv.log.append(entry)
            status, headers, data, delay = srv.app(srv, entry)
        if delay:
            time.sleep(delay / 1000.0)
        try:
            self.send_response(status)
            for k, v in headers.items():
                self.send_header(k, v)
            self.send_header("content-length", str(len(data)))
            self.send_header("connection", "close")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(data)
            self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass
        self.close_connection = True

    do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = do_HEAD = _handle


def gen_bytes(size, seed):
    """Deterministic test bytes (SHA-256 of seed:counter, joined): the same in the builder and the harness."""
    import hashlib
    out = bytearray()
    i = 0
    while len(out) < size:
        out += hashlib.sha256(f"{seed}:{i}".encode()).digest()
        i += 1
    return bytes(out[:size])


def _answer(spec):
    if "body_gen" in spec:
        data = gen_bytes(spec["body_gen"]["size"], spec["body_gen"]["seed"])
    elif "body_b64" in spec:
        data = base64.b64decode(spec["body_b64"])
    elif "json" in spec:
        data = json.dumps(spec["json"]).encode()
    else:
        data = spec.get("body", "").encode()
    headers = dict(spec.get("headers", {}))
    if "json" in spec:
        headers.setdefault("content-type", "application/json")
    return spec.get("status", 200), headers, data, spec.get("delay_ms", 0)


NOT_FOUND = (404, {"content-type": "application/json"}, b'{"error": "not found"}', 0)


def app_routes(srv, req):
    for i, r in enumerate(srv.config.get("routes", [])):
        if r.get("method", "GET") != req["method"] or r["path"] != req["path"]:
            continue
        if "query" in r and dict(req["query"]) != r["query"]:
            continue
        for k, v in r.get("require_headers", {}).items():
            if req["headers"].get(k) != v:
                return (401, {"content-type": "application/json"}, b'{"error": "unauthorized"}', 0)
        if "sequence" in r:
            k = srv.counters.get(i, 0)
            srv.counters[i] = k + 1
            return _answer(r["sequence"][min(k, len(r["sequence"]) - 1)])
        return _answer(r)
    return NOT_FOUND


def app_users(srv, req):
    """Task 028: POST /users with a bearer token; 201 new, 409 an email already there, 422 bad."""
    cfg = srv.config
    st = srv.state.setdefault("users", {"next": cfg.get("first_id", 100),
                                        "emails": dict(cfg.get("existing", {}))})
    js = {"content-type": "application/json"}
    if req["method"] != "POST" or req["path"] != "/users":
        return NOT_FOUND
    if req["headers"].get("authorization") != "Bearer " + cfg["token"]:
        return (401, js, b'{"error": "unauthorized"}', 0)
    try:
        u = json.loads(req["body"])
    except ValueError:
        return (400, js, b'{"error": "bad json"}', 0)
    if not isinstance(u, dict) or sorted(u) != ["email", "name", "plan"]:
        return (422, js, b'{"error": "fields must be name, email, plan"}', 0)
    if u["plan"] not in ("free", "pro", "team"):
        return (422, js, json.dumps({"error": "unknown plan " + str(u["plan"])}).encode(), 0)
    if "@" not in str(u["email"]):
        return (422, js, b'{"error": "bad email"}', 0)
    key = str(u["email"]).lower()
    if key in st["emails"]:
        return (409, js, json.dumps({"error": "exists", "id": st["emails"][key]}).encode(), 0)
    st["emails"][key] = st["next"]
    st["next"] += 1
    return (201, js, json.dumps({"id": st["emails"][key]}).encode(), 0)


APPS = {"routes": app_routes, "users": app_users}


class Fixture:
    """One HTTP fixture server for one case, on 127.0.0.1 and a port the OS picks."""

    def __init__(self, config):
        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), _Handler)
        self.httpd.daemon_threads = True
        self.httpd.lock = threading.Lock()
        self.httpd.log = []
        self.httpd.config = config
        self.httpd.state = {}
        self.httpd.counters = {}
        self.httpd.app = APPS[config["name"]]
        self.port = self.httpd.server_address[1]
        self.url = f"http://127.0.0.1:{self.port}"
        self.thread = threading.Thread(target=self.httpd.serve_forever, kwargs={"poll_interval": 0.05},
                                       daemon=True)
        self.thread.start()

    @property
    def log(self):
        return list(self.httpd.log)

    def close(self):
        self.httpd.shutdown()
        self.httpd.server_close()


# ---- the fixture program of task 027 ------------------------------------------------------------

TOOL_SOURCE = '''#!{python} -I
# DricsBench stdlib fixture: `stat-tool --stat -- NAME` prints "NAME: N bytes" for a file in the
# working directory. It logs every call (argv and MODE) to {log!r}.
import json, os, sys
with open({log!r}, "a") as f:
    f.write(json.dumps({{"argv": sys.argv[1:], "mode": os.environ.get("MODE")}}) + "\\n")
if os.environ.get("MODE") != "bench":
    sys.stderr.write("stat-tool: MODE must be bench\\n")
    sys.exit(65)
if len(sys.argv) != 4 or sys.argv[1] != "--stat" or sys.argv[2] != "--":
    sys.stderr.write("usage: stat-tool --stat -- NAME\\n")
    sys.exit(64)
name = sys.argv[3]
try:
    st = os.stat(name)
except OSError:
    sys.stderr.write("stat-tool: no such file: " + name + "\\n")
    sys.exit(2)
if not os.path.isfile(name):
    sys.stderr.write("stat-tool: not a file: " + name + "\\n")
    sys.exit(3)
print(name + ": " + str(st.st_size) + " bytes")
'''


def make_tool(tool_dir, python):
    os.makedirs(tool_dir, exist_ok=True)
    path = os.path.join(tool_dir, "stat-tool")
    log = os.path.join(tool_dir, "calls.jsonl")
    with open(path, "w") as f:
        f.write(TOOL_SOURCE.format(python=python, log=log))
    os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return path, log


# ---- checks on what a fixture recorded ----------------------------------------------------------

def _match_request(got, want):
    """Errors (a list) where a logged request differs from the expected one."""
    errs = []
    for k in ("method", "path"):
        if k in want and got[k] != want[k]:
            errs.append(f"{k} {got[k]!r}, expected {want[k]!r}")
    if "query" in want and dict(got["query"]) != want["query"]:
        errs.append(f"query {dict(got['query'])!r}, expected {want['query']!r}")
    for k, v in want.get("headers", {}).items():
        g = got["headers"].get(k)
        if k == "content-type" and g is not None:
            g = g.split(";")[0].strip().lower()
        if g != v:
            errs.append(f"header {k}: {got['headers'].get(k)!r}, expected {v!r}")
    for k in want.get("headers_absent", []):
        if k in got["headers"]:
            errs.append(f"header {k} should not be sent")
    if "json" in want:
        try:
            body = json.loads(got["body"])
        except ValueError:
            body = ("not JSON", got["body"][:200])
        if body != want["json"]:
            errs.append(f"JSON body {body!r}, expected {want['json']!r}")
    if "body" in want and got["body"] != want["body"]:
        errs.append(f"body {got['body'][:200]!r}, expected {want['body']!r}")
    return errs


def check_server(log, checks):
    """Run a case's `server` checks on a fixture log; returns a list of failure messages."""
    out = []
    if "count" in checks and len(log) != checks["count"]:
        out.append(f"server got {len(log)} requests, expected {checks['count']}: "
                   + ", ".join(f"{e['method']} {e['target']}" for e in log)[:600])
    if "requests" in checks:
        want = checks["requests"]
        got = list(log)
        if checks.get("any_order"):
            def key(e):
                return (e["method"], e["path"], sorted(e["query"]))
            got.sort(key=key)
            want = sorted(want, key=lambda w: (w.get("method", "GET"), w["path"],
                                               sorted((w.get("query") or {}).items())))
        if len(got) != len(want):
            out.append(f"server got {len(got)} requests, expected {len(want)}: "
                       + ", ".join(f"{e['method']} {e['target']}" for e in got)[:600])
        for i, (g, w) in enumerate(zip(got, want), 1):
            for e in _match_request(g, w):
                out.append(f"request {i} ({g['method']} {g['target'][:120]}): {e}")
    if "gaps_ms" in checks:
        times = [e["t_ms"] for e in log]
        for i, lo in enumerate(checks["gaps_ms"]):
            if i + 1 >= len(times):
                break
            gap = times[i + 1] - times[i]
            slack = checks.get("slack_ms", 40)
            if gap < lo - slack:
                out.append(f"request {i + 2} came {gap:.0f} ms after request {i + 1}; expected at least {lo} ms")
            hi = checks.get("max_gap_ms")
            if hi is not None and gap > lo + hi:
                out.append(f"request {i + 2} came {gap:.0f} ms after request {i + 1}; expected about {lo} ms")
    return out


def check_tool(log_path, checks):
    calls = []
    if os.path.exists(log_path):
        with open(log_path) as f:
            calls = [json.loads(line) for line in f if line.strip()]
    out = []
    want = checks.get("calls")
    if want is not None:
        got = [c["argv"] for c in calls]
        if got != want:
            out.append(f"the tool was called with {got!r}, expected {want!r}"[:1200])
    if checks.get("mode") is not None:
        bad = [c for c in calls if c["mode"] != checks["mode"]]
        if bad:
            out.append(f"the tool saw MODE={bad[0]['mode']!r}, expected {checks['mode']!r}")
    return out
