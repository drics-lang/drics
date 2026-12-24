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




def ptr(parts):
    return "".join("/" + str(p).replace("~", "~0").replace("/", "~1") for p in parts)


def is_int(v):
    return isinstance(v, int) and not isinstance(v, bool)


def is_num(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def check(doc):
    errs = []

    def e(parts, msg):
        errs.append({"path": ptr(parts), "message": msg})
    if not isinstance(doc, dict):
        e([], "must be an object")
        return errs
    for k in doc:
        if k not in ("id", "email", "items", "coupon"):
            e([k], "unknown key")
    if "id" not in doc:
        e(["id"], "required")
    elif not (isinstance(doc["id"], str) and re.fullmatch(r"[A-Z]{3}-[0-9]{4}", doc["id"])):
        e(["id"], "must look like ABC-1234")
    if "email" not in doc:
        e(["email"], "required")
    elif not (isinstance(doc["email"], str) and doc["email"].count("@") == 1 and not doc["email"].startswith("@")
              and not doc["email"].endswith("@")):
        e(["email"], "bad email")
    if "items" not in doc:
        e(["items"], "required")
    elif not isinstance(doc["items"], list) or not doc["items"]:
        e(["items"], "must be a non-empty array")
    else:
        for i, it in enumerate(doc["items"]):
            if not isinstance(it, dict):
                e(["items", i], "must be an object")
                continue
            for k in it:
                if k not in ("sku", "qty", "price"):
                    e(["items", i, k], "unknown key")
            if not (isinstance(it.get("sku"), str) and it["sku"]):
                e(["items", i, "sku"], "required non-empty string")
            if not (is_int(it.get("qty")) and 1 <= it["qty"] <= 100):
                e(["items", i, "qty"], "integer 1..100")
            if not (is_num(it.get("price")) and it["price"] >= 0):
                e(["items", i, "price"], "number >= 0")
    if "coupon" in doc and not (doc["coupon"] is None or isinstance(doc["coupon"], str)):
        e(["coupon"], "string or null")
    errs.sort(key=lambda x: x["path"].encode())
    return errs


class Validator:
    def __init__(self):
        self.checked = self.valid = 0

    def __call__(self, method, target, headers, body):
        path = urllib.parse.urlsplit(target).path
        if path == "/validate":
            if method != "POST":
                return jerr(405, "method not allowed")
            try:
                doc = json.loads(body.decode("utf-8"))
            except ValueError:
                return jerr(400, "bad json")
            errs = check(doc)
            self.checked += 1
            self.valid += not errs
            return jresp(200, {"valid": not errs, "errors": errs})
        if path == "/stats":
            if method != "GET":
                return jerr(405, "method not allowed")
            return jresp(200, {"checked": self.checked, "valid": self.valid})
        return jerr(404, "not found")


_main(Validator())
