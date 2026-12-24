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



with open("books.json", encoding="utf-8") as f:
    BOOKS = json.load(f)


def low(s):
    return "".join(chr(ord(c) + 32) if "A" <= c <= "Z" else c for c in s)


def app(method, target, headers, body):
    parts = urllib.parse.urlsplit(target)
    if parts.path != "/search":
        return jerr(404, "not found")
    if method != "GET":
        return jerr(405, "method not allowed")
    q = {}
    for k, v in urllib.parse.parse_qsl(parts.query, keep_blank_values=True):
        q.setdefault(k, v)
    q = {k: v for k, v in q.items() if v != ""}
    limit, offset = q.get("limit", "10"), q.get("offset", "0")
    if not re.fullmatch(r"[0-9]+", limit) or not 1 <= int(limit) <= 50:
        return jerr(400, "limit must be 1 to 50")
    if not re.fullmatch(r"[0-9]+", offset):
        return jerr(400, "offset must be 0 or more")
    limit, offset = int(limit), int(offset)
    hits = [b for b in BOOKS if ("q" not in q or low(q["q"]) in low(b["title"]))
            and ("author" not in q or low(q["author"]) == low(b["author"])) and ("tag" not in q or q["tag"] in b["tags"])]
    hits.sort(key=lambda b: (b["year"], b["id"]))
    nxt = None
    if offset + limit < len(hits):
        params = [(k, q[k]) for k in ("q", "author", "tag") if k in q] + [("limit", str(limit)), ("offset", str(offset + limit))]
        nxt = "/search?" + urllib.parse.urlencode(params)
    items = [{"id": b["id"], "title": b["title"], "year": b["year"]} for b in hits[offset:offset + limit]]
    return jresp(200, {"total": len(hits), "items": items, "next": nxt})


_main(app)
