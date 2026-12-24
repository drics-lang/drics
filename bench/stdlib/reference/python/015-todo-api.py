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




class Todos:
    def __init__(self):
        self.items, self.next = {}, 1

    def __call__(self, method, target, headers, body):
        parts = urllib.parse.urlsplit(target)
        path, query = parts.path, urllib.parse.parse_qs(parts.query, keep_blank_values=True)
        if path == "/todos":
            if method == "GET":
                items = [self.items[i] for i in sorted(self.items)]
                if "done" in query:
                    d = query["done"][0]
                    if d not in ("true", "false"):
                        return jerr(400, "done must be true or false")
                    items = [t for t in items if t["done"] == (d == "true")]
                return jresp(200, items)
            if method == "POST":
                obj = parse(body)
                if obj is None:
                    return jerr(400, "body must be a JSON object")
                title = obj.get("title")
                done = obj.get("done", False)
                if not isinstance(title, str) or not title.strip() or not isinstance(done, bool):
                    return jerr(400, "bad todo")
                t = {"id": self.next, "title": title.strip(), "done": done}
                self.items[self.next] = t
                self.next += 1
                return jresp(201, t)
            return jerr(405, "method not allowed")
        m = re.fullmatch(r"/todos/([^/]+)", path)
        if not m:
            return jerr(404, "not found")
        if method not in ("GET", "PATCH", "DELETE"):
            return jerr(405, "method not allowed")
        tid = int(m.group(1)) if re.fullmatch(r"[0-9]+", m.group(1)) else None
        if tid not in self.items:
            return jerr(404, "no such todo")
        t = self.items[tid]
        if method == "GET":
            return jresp(200, t)
        if method == "DELETE":
            del self.items[tid]
            return 204, {}, b""
        obj = parse(body)
        if obj is None:
            return jerr(400, "body must be a JSON object")
        new = dict(t)
        if "title" in obj:
            if not isinstance(obj["title"], str) or not obj["title"].strip():
                return jerr(400, "bad title")
            new["title"] = obj["title"].strip()
        if "done" in obj:
            if not isinstance(obj["done"], bool):
                return jerr(400, "bad done")
            new["done"] = obj["done"]
        self.items[tid] = new
        return jresp(200, new)


def parse(body):
    try:
        obj = json.loads(body.decode("utf-8"))
    except ValueError:
        return None
    return obj if isinstance(obj, dict) else None


_main(Todos())
