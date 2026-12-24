import hashlib
import hmac
import json
import os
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




class Hooks:
    def __init__(self):
        self.secret = os.environ.get("WEBHOOK_SECRET", "").encode()
        self.events, self.ids = [], set()

    def __call__(self, method, target, headers, body):
        parts = urllib.parse.urlsplit(target)
        q = dict(urllib.parse.parse_qsl(parts.query))
        if parts.path == "/webhook":
            if method != "POST":
                return jerr(405, "method not allowed")
            want = "sha256=" + hmac.new(self.secret, body, hashlib.sha256).hexdigest()
            got = headers.get("x-signature", "")
            if not got.startswith("sha256=") or not hmac.compare_digest(("sha256=" + got[7:].lower()).encode(), want.encode()):
                return jerr(401, "bad signature")
            try:
                ev = json.loads(body.decode("utf-8"))
            except ValueError:
                return jerr(400, "bad json")
            if not isinstance(ev, dict) or not isinstance(ev.get("id"), str) or not isinstance(ev.get("type"), str) or "data" not in ev:
                return jerr(400, "bad event")
            if ev["id"] in self.ids:
                return jresp(200, {"status": "duplicate"})
            self.ids.add(ev["id"])
            self.events.append({"id": ev["id"], "type": ev["type"]})
            return jresp(202, {"status": "accepted"})
        if parts.path == "/events":
            if method != "GET":
                return jerr(405, "method not allowed")
            evs = [e for e in self.events if "type" not in q or e["type"] == q["type"]]
            return jresp(200, {"events": evs})
        return jerr(404, "not found")


_main(Hooks())
