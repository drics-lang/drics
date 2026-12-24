import os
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



TYPES = {".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".json": "application/json",
         ".txt": "text/plain; charset=utf-8", ".png": "image/png"}


def decode(s):
    out = bytearray()
    i = 0
    while i < len(s):
        if s[i] == "%":
            if not re.fullmatch(r"[0-9A-Fa-f]{2}", s[i + 1:i + 3]):
                return None
            out.append(int(s[i + 1:i + 3], 16))
            i += 3
        else:
            out += s[i].encode()
            i += 1
    try:
        return out.decode("utf-8")
    except UnicodeDecodeError:
        return None


def app(method, target, headers, body):
    raw = target.split("?", 1)[0]
    if not raw.startswith("/static/"):
        return jerr(404, "not found")
    if method != "GET":
        return jerr(405, "method not allowed")
    p = decode(raw[len("/static/"):])
    if p is None:
        return jerr(400, "bad escape")
    parts = p.split("/")
    if any(x in ("", ".", "..") or "\\" in x or "\0" in x for x in parts):
        return jerr(400, "bad path")
    if any(x.startswith(".") for x in parts):
        return jerr(404, "not found")
    full = os.path.join("public", *parts)
    if not os.path.isfile(full):
        return jerr(404, "not found")
    with open(full, "rb") as f:
        data = f.read()
    ext = os.path.splitext(parts[-1])[1].lower()
    return 200, {"content-type": TYPES.get(ext, "application/octet-stream")}, data


_main(app)
