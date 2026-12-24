import json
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




class Store:
    def __init__(self):
        self.d = {}

    def __call__(self, method, target, headers, body):
        path = urllib.parse.urlsplit(target).path
        if path == "/kv":
            if method != "GET":
                return jerr(405, "method not allowed")
            return jresp(200, {"keys": sorted(self.d, key=lambda k: k.encode())})
        if not path.startswith("/kv/"):
            return jerr(404, "not found")
        key = path[4:]
        if method not in ("GET", "PUT", "DELETE"):
            return jerr(405, "method not allowed")
        if not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", key):
            return jerr(400, "bad key")
        cur = self.d.get(key)
        etag = f'"v{cur[0]}"' if cur else None
        if method == "GET":
            if not cur:
                return jerr(404, "no such key")
            if headers.get("if-none-match") == etag:
                return 304, {"etag": etag}, b""
            return 200, {"content-type": "text/plain; charset=utf-8", "etag": etag}, cur[1].encode()
        if "if-match" in headers and (not cur or headers["if-match"] != etag):
            if method == "DELETE" and not cur:
                return jerr(404, "no such key")
            return jerr(412, "etag does not match")
        if method == "DELETE":
            if not cur:
                return jerr(404, "no such key")
            del self.d[key]
            return 204, {}, b""
        if headers.get("if-none-match") == "*" and cur:
            return jerr(412, "key exists")
        v = cur[0] + 1 if cur else 1
        self.d[key] = (v, body.decode("utf-8"))
        s, h, b = jresp(200 if cur else 201, {"key": key, "version": v})
        h["etag"] = f'"v{v}"'
        return s, h, b


_main(Store())
