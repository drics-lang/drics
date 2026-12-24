import hashlib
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




class Links:
    def __init__(self):
        self.links = {}

    def view(self, c):
        u, v = self.links[c]
        return {"code": c, "url": u, "visits": v}

    def __call__(self, method, target, headers, body):
        path = urllib.parse.urlsplit(target).path
        if path == "/links":
            if method == "GET":
                ls = sorted(self.links, key=lambda c: (-self.links[c][1], c))
                return jresp(200, {"links": [self.view(c) for c in ls]})
            if method != "POST":
                return jerr(405, "method not allowed")
            try:
                obj = json.loads(body.decode("utf-8"))
            except ValueError:
                return jerr(400, "bad json")
            u = obj.get("url") if isinstance(obj, dict) else None
            if not isinstance(u, str) or not re.fullmatch(r"https?://[^/?#]+.*", u, re.S) or re.search(r"[ \t\r\n]", u):
                return jerr(400, "bad url")
            c = hashlib.sha256(u.encode()).hexdigest()[:8]
            new = c not in self.links
            if new:
                self.links[c] = [u, 0]
            return jresp(201 if new else 200, {"code": c, "url": u, "short": "/r/" + c})
        m = re.fullmatch(r"/(r|links)/([^/]*)", path)
        if not m:
            return jerr(404, "not found")
        if method != "GET":
            return jerr(405, "method not allowed")
        c = m.group(2)
        if c not in self.links:
            return jerr(404, "no such link")
        if m.group(1) == "r":
            self.links[c][1] += 1
            return 302, {"location": self.links[c][0]}, b""
        return jresp(200, self.view(c))


_main(Links())
