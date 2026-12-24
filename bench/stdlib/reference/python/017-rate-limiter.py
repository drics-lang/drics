import re
import urllib.parse
# ---- serve / handle (the same handler behind both) ----
import json as _json
import sys as _sys
from http.server import BaseHTTPRequestHandler as _BH, HTTPServer as _HS


def _main(app):
    if len(_sys.argv) >= 2 and _sys.argv[1] == "handle":
        for line in _sys.stdin:
            if not line.strip():
                continue
            r = _json.loads(line)
            st, h, b = app(r["method"], r["path"], {k.lower(): v for k, v in r.get("headers", {}).items()},
                           r.get("body", "").encode("utf-8"))
            print(_json.dumps({"status": st, "headers": h, "body": b.decode("utf-8", "replace")}), flush=True)
        return
    if len(_sys.argv) != 3 or _sys.argv[1] != "serve":
        print("usage: PROG serve PORT | PROG handle", file=_sys.stderr)
        _sys.exit(2)

    class H(_BH):
        protocol_version = "HTTP/1.1"

        def log_message(self, *a):
            pass

        def _do(self):
            n = int(self.headers.get("content-length") or 0)
            body = self.rfile.read(n) if n else b""
            st, h, b = app(self.command, self.path, {k.lower(): v for k, v in self.headers.items()}, body)
            self.send_response(st)
            for k, v in h.items():
                self.send_header(k, v)
            self.send_header("content-length", str(len(b)))
            self.end_headers()
            self.wfile.write(b)

        do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = do_HEAD = do_OPTIONS = _do

    _HS(("127.0.0.1", int(_sys.argv[2])), H).serve_forever()


def jresp(status, obj):
    return status, {"content-type": "application/json"}, _json.dumps(obj, ensure_ascii=False).encode("utf-8")


def jerr(status, msg):
    return jresp(status, {"error": msg})



CAP, TOKEN = 10000, 2000


class Limiter:
    def __init__(self):
        self.b, self.stats = {}, {}

    def __call__(self, method, target, headers, body):
        path = urllib.parse.urlsplit(target).path
        if path == "/stats" and method == "GET":
            return jresp(200, self.stats)
        if not path.startswith("/api/"):
            return jerr(404, "not found")
        key = headers.get("x-api-key")
        if key is None:
            return jerr(401, "missing x-api-key")
        now = headers.get("x-now", "")
        if not re.fullmatch(r"[0-9]+", now):
            return jerr(400, "bad x-now")
        now = int(now)
        units, last = self.b.get(key, (CAP, now))
        units = min(CAP, units + max(0, now - last))
        last = max(last, now)
        st = self.stats.setdefault(key, {"allowed": 0, "limited": 0})
        if units >= TOKEN:
            units -= TOKEN
            self.b[key] = (units, last)
            st["allowed"] += 1
            return jresp(200, {"ok": True, "remaining": units // TOKEN})
        self.b[key] = (units, last)
        st["limited"] += 1
        s, h, b = jerr(429, "rate limited")
        h["retry-after"] = str((TOKEN - units + 999) // 1000)
        return s, h, b


_main(Limiter())
