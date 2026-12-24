"""The service group of the stdlib tier: tasks 015-022. Each case is a list of HTTP requests, run once
through `PROG handle` (JSON lines, no socket) and once through `PROG serve PORT` (loopback HTTP)."""
import base64
import hashlib
import hmac
import json
import random
import urllib.parse

from fixtures import gen_bytes

SERVE = "Io,Env,Net.listen:$PORT"
SERVE_FILES = "Io,Env,File:$DIR,Net.listen:$PORT"
TASKS = []
ERR = ["error"]


def task(**t):
    t["service"] = True
    t["kind"] = "service"
    TASKS.append(t)
    return t


def R(method, path, send=None, hdrs=None, **expect):
    """A request (`send` is the body: a str, or a value sent as JSON; `hdrs` its headers) and what the
    answer must be (`status`, and `json`, `json_keys`, `json_has`, `body`, `headers`, `check`)."""
    body = send
    if body is not None and not isinstance(body, str):
        body = json.dumps(body, ensure_ascii=False)
    r = {"method": method, "path": path, "headers": dict(hdrs or {}), "expect": expect}
    if body is not None:
        r["body"] = body
        if method in ("POST", "PUT", "PATCH") and "content-type" not in r["headers"]:
            r["headers"]["content-type"] = "application/json"
    return r


def E(status, **kw):
    """Expect a JSON error body."""
    return dict(status=status, json_keys=ERR, **kw)


def svc_case(name, requests, **kw):
    c = {"name": name, "requests": requests}
    c.update(kw)
    return c


def err(method, path, status, body=None, headers=None):
    return R(method, path, body, headers, status=status, json_keys=ERR)


# ---- 015 todo API -------------------------------------------------------------------------------

def todo(i, title, done=False):
    return {"id": i, "title": title, "done": done}


T1, T2 = todo(1, "Buy milk"), todo(2, "Write tests", True)

task(
    id="015-todo-api", title="To-do list HTTP API", group="service", difficulty="medium",
    tags=["service", "http", "json", "routing"],
    drics_allow=SERVE,
    description="""
A to-do list service with JSON bodies. A todo is {"id": 1, "title": "Buy milk", "done": false}. Ids
start at 1 and go up by one for each todo created; an id is never used again, even after a delete.

- `POST /todos` with a JSON object {"title": TEXT} and, optionally, "done": BOOL. TEXT must be a string
  that is not empty after removing spaces at both ends; it is stored without them. `done` defaults to
  false. Answer 201 with the new todo.
- `GET /todos`: 200 with a JSON array of every todo, by id. With the query `?done=true` or
  `?done=false`, only those todos; any other value of `done` is a 400.
- `GET /todos/ID`: 200 with the todo.
- `PATCH /todos/ID` with a JSON object that may set "title" (by the same rule as POST) and "done" (a
  bool); other keys are ignored. Answer 200 with the updated todo.
- `DELETE /todos/ID`: 204 with an empty body.

An ID that is not the decimal number of an existing todo is a 404, checked before the body. A body that
is not valid JSON, not an object, or breaks a rule above is a 400. A path that is not one of these is a
404, and a method these paths do not take is a 405. Every 400, 404 and 405 answers with a JSON body
{"error": MESSAGE} (any message).
""",
    example="""
    POST /todos  {"title": "  Buy milk "}   ->  201 {"id": 1, "title": "Buy milk", "done": false}
    GET /todos?done=true                    ->  200 []
    PATCH /todos/1  {"done": true}          ->  200 {"id": 1, "title": "Buy milk", "done": true}
    DELETE /todos/1                         ->  204 (empty body)
    GET /todos/1                            ->  404 {"error": "no such todo"}
""",
    cases=[
        svc_case("crud", [
            R("GET", "/todos", status=200, json=[]),
            R("POST", "/todos", {"title": "  Buy milk "}, status=201, json=T1),
            R("POST", "/todos", {"title": "Write tests", "done": True}, status=201, json=T2),
            err("POST", "/todos", 400, {"title": "   "}),
            err("POST", "/todos", 400, "not json"),
            err("POST", "/todos", 400, [1, 2]),
            err("POST", "/todos", 400, {"title": 5}),
            err("POST", "/todos", 400, {"done": True}),
            R("GET", "/todos", status=200, json=[T1, T2]),
            R("GET", "/todos?done=true", status=200, json=[T2]),
            err("GET", "/todos?done=maybe", 400),
            R("PATCH", "/todos/1", {"done": True, "extra": 1}, status=200, json=todo(1, "Buy milk", True)),
            err("PATCH", "/todos/1", 400, {"done": "yes"}),
            err("PATCH", "/todos/9", 404, {"done": True}),
            err("PATCH", "/todos/9", 404, "not json"),
            err("GET", "/todos/abc", 404),
            R("DELETE", "/todos/2", status=204, body=""),
            err("DELETE", "/todos/2", 404),
            err("GET", "/todos/2", 404),
            R("POST", "/todos", {"title": "Third"}, status=201, json=todo(3, "Third")),
            R("GET", "/todos?done=false", status=200, json=[todo(3, "Third")]),
            err("PUT", "/todos", 405, "{}"),
            err("GET", "/nope", 404),
            err("DELETE", "/todos", 405),
            R("GET", "/todos/1", status=200, json=todo(1, "Buy milk", True)),
        ]),
        svc_case("titles and paths", [
            R("POST", "/todos", {"title": "Café ☕"}, status=201, json=todo(1, "Café ☕")),
            R("PATCH", "/todos/1", {"title": "  New  "}, status=200, json=todo(1, "New")),
            err("PATCH", "/todos/1", 400, {"title": ""}),
            err("PATCH", "/todos/1", 400, {"title": None}),
            err("POST", "/todos", 400, {"title": "x", "done": "no"}),
            R("GET", "/todos/1", status=200, json=todo(1, "New")),
            err("GET", "/todos/", 404),
            err("GET", "/todos/1/x", 404),
            err("GET", "/todos/-1", 404),
            R("PATCH", "/todos/1", {}, status=200, json=todo(1, "New")),
            R("GET", "/todos", status=200, json=[todo(1, "New")]),
        ]),
    ],
)

# ---- 016 webhook receiver -----------------------------------------------------------------------

SECRET = "s3cr3t-key"


def sig(body, secret=SECRET):
    return "sha256=" + hmac.new(secret.encode(), body.encode(), hashlib.sha256).hexdigest()


B1 = '{"id":"evt_1","type":"order.paid","data":{"amount":1250}}'
B2 = '{"id": "evt_2", "type": "order.refunded", "data": null}'
B3 = '{"id":"evt_3","type":"order.paid","data":{}}'
B5 = '{"id":"evt_5","type":"order.paid","data":{"note":"café ☕"}}'
B6 = '{"type":"user.created","id":"evt_6","data":[1,2],"extra":true}'


def hook(body, signature, **exp):
    h = {"content-type": "application/json"}
    if signature is not None:
        h["x-signature"] = signature
    return R("POST", "/webhook", body, h, **exp)


task(
    id="016-webhook-hmac", title="Webhook receiver with HMAC signatures", group="service", difficulty="medium",
    tags=["service", "http", "hmac", "security", "json"],
    drics_allow=SERVE,
    description="""
A webhook receiver. The shared secret is the value of the environment variable `WEBHOOK_SECRET`.

- `POST /webhook`: the body is an event. The header `x-signature` must be `sha256=` followed by the hex
  HMAC-SHA256 of the raw body bytes, keyed with the secret (the hex digits may be in either case).
  Check the signature first: a missing or wrong signature is a 401. Compare it in constant time.
  Then the body must be a JSON object with a string `id`, a string `type` and a `data` key (any value,
  `null` included); other keys are allowed. Anything else is a 400. An event whose `id` was already
  accepted is answered 200 {"status": "duplicate"}; any other event is accepted: 202
  {"status": "accepted"}.
- `GET /events`: 200 {"events": [{"id": ID, "type": TYPE}, ...]}, the accepted events in the order they
  arrived. With the query `?type=T`, only the events of type T.

Other paths are a 404, and other methods on these two paths a 405. Every 400, 401, 404 and 405 answers
with a JSON body {"error": MESSAGE}.
""",
    example=f"""
With `WEBHOOK_SECRET=s3cr3t-key`, the body `{B1}` is signed
`{sig(B1)}`:

    POST /webhook (that body and x-signature)   ->  202 {{"status": "accepted"}}
    POST /webhook (the same again)               ->  200 {{"status": "duplicate"}}
    POST /webhook (no x-signature)               ->  401 {{"error": "bad signature"}}
    GET /events                                  ->  200 {{"events": [{{"id": "evt_1", "type": "order.paid"}}]}}
""",
    cases=[
        svc_case("events", [
            hook(B1, sig(B1), status=202, json={"status": "accepted"}),
            hook(B1, sig(B1).upper().replace("SHA256=", "sha256="), status=200, json={"status": "duplicate"}),
            hook(B2, sig(B2), status=202, json={"status": "accepted"}),
            hook(B3, sig(B3 + " "), status=401, json_keys=ERR),
            hook(B3, None, status=401, json_keys=ERR),
            hook(B3, "sha1=" + sig(B3)[7:], status=401, json_keys=ERR),
            hook(B3, "sha256=zz", status=401, json_keys=ERR),
            hook(B3, sig(B3, "other-secret"), status=401, json_keys=ERR),
            hook('{"id": 3, "type": "x", "data": 1}', sig('{"id": 3, "type": "x", "data": 1}'), status=400, json_keys=ERR),
            hook("not json", sig("not json"), status=400, json_keys=ERR),
            hook('{"id":"evt_4","type":"user.created"}', sig('{"id":"evt_4","type":"user.created"}'), status=400, json_keys=ERR),
            hook("[1]", sig("[1]"), status=400, json_keys=ERR),
            hook(B5, sig(B5), status=202, json={"status": "accepted"}),
            hook(B6, sig(B6), status=202, json={"status": "accepted"}),
            R("GET", "/events", status=200, json={"events": [{"id": "evt_1", "type": "order.paid"},
                                                             {"id": "evt_2", "type": "order.refunded"},
                                                             {"id": "evt_5", "type": "order.paid"},
                                                             {"id": "evt_6", "type": "user.created"}]}),
            R("GET", "/events?type=order.paid", status=200, json={"events": [{"id": "evt_1", "type": "order.paid"},
                                                                             {"id": "evt_5", "type": "order.paid"}]}),
            R("GET", "/events?type=none", status=200, json={"events": []}),
            err("GET", "/webhook", 405),
            err("POST", "/events", 405, "{}"),
            err("GET", "/x", 404),
        ], env={"WEBHOOK_SECRET": SECRET}),
        svc_case("another secret", [
            hook(B1, sig(B1), status=401, json_keys=ERR),
            hook(B1, sig(B1, "k2"), status=202, json={"status": "accepted"}),
            R("GET", "/events", status=200, json={"events": [{"id": "evt_1", "type": "order.paid"}]}),
        ], env={"WEBHOOK_SECRET": "k2"}),
    ],
)

# ---- 017 rate limiter ---------------------------------------------------------------------------


def api(key, now, path="/api/data", method="GET", **exp):
    h = {}
    if key is not None:
        h["x-api-key"] = key
    if now is not None:
        h["x-now"] = str(now)
    return R(method, path, "{}" if method == "POST" else None, h, **exp)


def ok(n):
    return {"status": 200, "json": {"ok": True, "remaining": n}}


def limited(retry):
    return {"status": 429, "json_keys": ERR, "headers": {"retry-after": str(retry)}}


task(
    id="017-rate-limiter", title="Token-bucket rate limiter", group="service", difficulty="hard",
    tags=["service", "http", "rate-limit", "state"],
    drics_allow=SERVE,
    description="""
An API with a rate limit per client. Time comes from the requests, never from a clock: every request
to a path under `/api/` carries the header `x-now`, the current time in milliseconds.

Every request whose path starts with `/api/` (any method):
- names its client with the header `x-api-key`; without it, answer 401. Then, without an `x-now` that is
  a non-negative integer (digits only), answer 400.
- Each client has a token bucket that holds at most 5 tokens and gains 1 token every 2000 ms,
  continuously (after 500 ms it has gained a quarter of a token). A client's bucket is full at its
  first request. If `x-now` is earlier than the client's latest time seen, no time has passed (and the
  latest time stays as it was).
- If at least one whole token is there, the request takes one: 200 {"ok": true, "remaining": N}, N being
  the whole tokens left (rounded down). Otherwise 429 {"error": MESSAGE} with the header `retry-after`:
  the number of seconds, rounded up, until the bucket holds a whole token; no token is taken.
To stay exact, count in units of 1/2000 of a token (one unit per millisecond).

`GET /stats`: 200 {KEY: {"allowed": N, "limited": M}, ...} for every client seen (only requests that
got a 200 or a 429 count). Any other path is a 404 with a JSON body {"error": MESSAGE}; 400 and 401 have
one too.
""",
    example="""
    GET /api/data  (x-api-key: a, x-now: 0)     ->  200 {"ok": true, "remaining": 4}
    ... four more at x-now 0                    ->  200 remaining 3, 2, 1, 0
    GET /api/data  (x-api-key: a, x-now: 500)   ->  429 {"error": "rate limited"}, retry-after: 2
    GET /api/data  (x-api-key: a, x-now: 2000)  ->  200 {"ok": true, "remaining": 0}
""",
    cases=[
        svc_case("bucket", [
            api("a", 0, **ok(4)), api("a", 0, **ok(3)), api("a", 0, method="POST", path="/api/other", **ok(2)),
            api("a", 0, **ok(1)), api("a", 0, **ok(0)),
            api("a", 0, **limited(2)), api("a", 500, **limited(2)), api("a", 1999, **limited(1)),
            api("a", 2000, **ok(0)),
            api("b", 2000, **ok(4)),
            api("a", 1000, **limited(2)),
            api("a", 3000, **limited(1)),
            api("a", 100000, **ok(4)),
            api(None, 5, status=401, json_keys=ERR),
            api("c", None, status=400, json_keys=ERR),
            api("c", "abc", status=400, json_keys=ERR),
            api("c", "-5", status=400, json_keys=ERR),
            api("c", "1.5", status=400, json_keys=ERR),
            R("GET", "/stats", status=200, json={"a": {"allowed": 7, "limited": 5}, "b": {"allowed": 1, "limited": 0}}),
            err("GET", "/other", 404),
        ]),
        svc_case("refill", [
            api("k", 10**12, **ok(4)), api("k", 10**12, **ok(3)), api("k", 10**12, **ok(2)),
            api("k", 10**12, **ok(1)), api("k", 10**12, **ok(0)),
            api("k", 10**12 + 1000, **limited(1)),
            api("k", 10**12 + 4000, **ok(1)),
            api("k", 10**12 + 4000, **ok(0)),
            api("k", 10**12 + 4001, **limited(2)),
            api("k", 10**12 + 9999, **ok(1)),
            R("GET", "/stats", status=200, json={"k": {"allowed": 8, "limited": 2}}),
        ]),
    ],
)

# ---- 018 JSON validation endpoint ---------------------------------------------------------------


def val(body, paths):
    return R("POST", "/validate", body, status=200, check="validate", paths=paths)


GOOD = {"id": "ABC-1234", "email": "a@b.co", "items": [{"sku": "X1", "qty": 2, "price": 9.99}], "coupon": None}
MANY = {"id": "ZZZ-0000", "email": "x@y", "items": [{"sku": "s", "qty": 1 if i not in (2, 10) else 0, "price": 1}
                                                    for i in range(12)]}

task(
    id="018-json-validate", title="JSON validation endpoint", group="service", difficulty="hard",
    tags=["service", "http", "json", "validation", "json-pointer"],
    drics_allow=SERVE,
    description="""
`POST /validate` checks its JSON body against the order schema below and answers 200 {"valid": BOOL,
"errors": [{"path": POINTER, "message": TEXT}, ...]}: one error for each place that breaks a rule,
sorted by path in byte order, and `valid` true exactly when there is none. A body that is not valid JSON
is a 400 {"error": MESSAGE}. `GET /stats` answers 200 {"checked": N, "valid": M}, counting the 200
answers of `/validate` and how many of them were valid. Other paths are a 404 and other methods on these
paths a 405, with a JSON body {"error": MESSAGE}.

The schema. The body must be an object (else there is one error, at path ""). Its keys:
- `id` (required): a string of three capital letters `A`-`Z`, `-`, and four digits (`ABC-1234`);
- `email` (required): a string with exactly one `@`, with at least one character before it and one after;
- `items` (required): a non-empty array. Each item must be an object with exactly these keys: `sku`
  (a non-empty string), `qty` (an integer from 1 to 100) and `price` (a number, 0 or more);
- `coupon` (optional): a string or `null`;
- no other key.

A path is a JSON Pointer (RFC 6901): `/id`, `/items/0/qty`, and `` for the whole body; in a key, `~` is
written `~0` and `/` is written `~1`. A missing required key is an error at its path (`/email`); a key
that is not allowed is an error at its path (`/extra`, `/items/0/color`); a value of the wrong type or
out of range is an error at its path. When `items` is not an array or is empty, there is one error at
`/items` and nothing inside is checked; an item that is not an object is one error at `/items/N`. The
messages are free text: only the paths are compared. Integers in the tests have no fraction or exponent
(`2`, not `2.0`); `2.5` is not an integer.
""",
    example="""
    POST /validate {"id": "ABC-1234", "email": "a@b.co", "items": [{"sku": "X1", "qty": 2, "price": 9.99}]}
        ->  200 {"valid": true, "errors": []}
    POST /validate {"id": "abc", "items": []}
        ->  200 {"valid": false, "errors": [{"path": "/email", "message": "required"},
                 {"path": "/id", "message": "must look like ABC-1234"}, {"path": "/items", "message": "must not be empty"}]}
""",
    cases=[
        svc_case("orders", [
            val(GOOD, []),
            val({"id": "abc-1234", "email": "a@@b", "items": [{"sku": "", "qty": 0, "price": -1, "color": "red"},
                                                             {"sku": "Y", "qty": 101, "price": "1"}],
                 "extra": 1, "a/b~c": 2},
                ["/a~1b~0c", "/email", "/extra", "/id", "/items/0/color", "/items/0/price", "/items/0/qty",
                 "/items/0/sku", "/items/1/price", "/items/1/qty"]),
            val([], [""]),
            val({}, ["/email", "/id", "/items"]),
            val({"id": "ABC-1234", "email": "x@y", "items": []}, ["/items"]),
            val({"id": "ABC-1234", "email": "x@y", "items": "no", "coupon": 5}, ["/coupon", "/items"]),
            val({"id": "ABC-12345", "email": "@y", "items": [1, {"sku": "a", "qty": 2.5, "price": 0}]},
                ["/email", "/id", "/items/0", "/items/1/qty"]),
            err("POST", "/validate", 400, "not json"),
            val("null", [""]),
            val({"id": "ABC-1234", "email": "a@b@c", "items": [{"sku": "a", "qty": 100, "price": 0}], "coupon": "X"},
                ["/email"]),
            val({"id": 7, "email": ["a@b"], "items": [{"qty": 1}], "coupon": None}, ["/email", "/id", "/items/0/price", "/items/0/sku"]),
            val(MANY, ["/items/10/qty", "/items/2/qty"]),
            val(dict(GOOD, coupon="SAVE10"), []),
            R("GET", "/stats", status=200, json={"checked": 12, "valid": 2}),
            err("GET", "/validate", 405),
            err("GET", "/nope", 404),
        ]),
    ],
)

# ---- 019 key-value store with ETags --------------------------------------------------------------


def put(key, value, hdrs=None, **exp):
    return R("PUT", "/kv/" + key, value, dict({"content-type": "text/plain"}, **(hdrs or {})), **exp)


def kv(key, v, status):
    return {"status": status, "json": {"key": key, "version": v}, "headers": {"etag": f'"v{v}"'}}


LONG = "k" * 64

task(
    id="019-kv-etag", title="Key-value store with ETags", group="service", difficulty="hard",
    tags=["service", "http", "etag", "conditional-requests", "state"],
    drics_allow=SERVE,
    description="""
A key-value store with versions and conditional requests. A key is 1 to 64 characters from `A-Z`,
`a-z`, `0-9`, `_` and `-`; a request for `/kv/KEY` with any other key is a 400. A value is text. Each key
has a version: 1 when it is created, one more at each change. Its ETag is `"vN"`, quotes included
(`"v3"`). A deleted key is gone: creating it again starts at version 1.

- `PUT /kv/KEY` with the value as the body creates the key (201) or replaces its value (200), and
  answers {"key": KEY, "version": N} with the header `etag`.
  With the header `if-match: ETAG`, it does so only if the key exists and ETAG is its current ETag;
  else 412. With `if-none-match: *`, only if the key does not exist; else 412.
- `GET /kv/KEY`: 200 with the value as the body, the header `content-type: text/plain; charset=utf-8`
  and the header `etag`. With `if-none-match: ETAG` equal to the current ETag: 304 with an empty body
  and the header `etag`. A missing key is a 404.
- `DELETE /kv/KEY`: 204 with an empty body, with the same `if-match` rule as PUT (412). A missing key is
  a 404.
- `GET /kv`: 200 {"keys": [...]}, every key in byte order.

The 400, 404, 405 (a method these paths do not take) and 412 answers have a JSON body {"error":
MESSAGE}. Any other path is a 404.
""",
    example="""
    PUT /kv/color "blue"                           ->  201 {"key": "color", "version": 1}, etag: "v1"
    PUT /kv/color "red" (if-match: "v1")           ->  200 {"key": "color", "version": 2}, etag: "v2"
    PUT /kv/color "pink" (if-match: "v1")          ->  412 {"error": "etag does not match"}
    GET /kv/color (if-none-match: "v2")            ->  304, etag: "v2"
""",
    cases=[
        svc_case("versions", [
            R("GET", "/kv", status=200, json={"keys": []}),
            put("color", "blue", **kv("color", 1, 201)),
            put("color", "green", **kv("color", 2, 200)),
            put("color", "red", {"if-match": '"v1"'}, status=412, json_keys=ERR),
            put("color", "red", {"if-match": '"v2"'}, **kv("color", 3, 200)),
            put("color", "x", {"if-none-match": "*"}, status=412, json_keys=ERR),
            put("size", "XL", {"if-none-match": "*"}, **kv("size", 1, 201)),
            put("Zed", "z", **kv("Zed", 1, 201)),
            R("GET", "/kv/color", status=200, body="red", headers={"content-type": "text/plain", "etag": '"v3"'}),
            R("GET", "/kv/color", hdrs={"if-none-match": '"v3"'}, status=304, body="", headers_present=["etag"]),
            R("GET", "/kv/color", hdrs={"if-none-match": '"v2"'}, status=200, body="red"),
            put("bad!key", "v", status=400, json_keys=ERR),
            put("new", "v", {"if-match": '"v1"'}, status=412, json_keys=ERR),
            err("GET", "/kv/new", 404),
            R("GET", "/kv", status=200, json={"keys": ["Zed", "color", "size"]}),
            err("DELETE", "/kv/color", 412, headers={"if-match": '"v1"'}),
            R("DELETE", "/kv/color", hdrs={"if-match": '"v3"'}, status=204, body=""),
            err("GET", "/kv/color", 404),
            err("DELETE", "/kv/color", 404),
            put("color", "again", **kv("color", 1, 201)),
            err("POST", "/kv/color", 405, "x"),
            err("GET", "/other", 404),
            put("", "v", status=400, json_keys=ERR),
            put(LONG + "k", "v", status=400, json_keys=ERR),
            put(LONG, "naïve ☃\nline 2", **kv(LONG, 1, 201)),
            R("GET", "/kv/" + LONG, status=200, body="naïve ☃\nline 2"),
            put("e", "", **kv("e", 1, 201)),
            R("GET", "/kv/e", status=200, body=""),
            R("GET", "/kv", status=200, json={"keys": ["Zed", "color", "e", LONG, "size"]}),
        ]),
    ],
)

# ---- 020 URL shortener --------------------------------------------------------------------------


def code(u):
    return hashlib.sha256(u.encode()).hexdigest()[:8]


U1, U2, U3 = "https://example.com/a?b=1", "http://drics.dev", "https://exämple.org/ünï#frag"

task(
    id="020-url-shortener", title="Link shortener", group="service", difficulty="medium",
    tags=["service", "http", "hashing", "redirects", "json"],
    drics_allow=SERVE,
    description="""
A link shortener.

- `POST /links` with a JSON object {"url": TEXT}. TEXT must be `http://` or `https://` (lowercase),
  then a host part of at least one character that runs to the first `/`, `?`, `#` or the end, and must
  hold no space, tab or line end anywhere; otherwise, or for a body that is not a JSON object with a
  string `url`, answer 400. The link's code is the first 8 hex digits (lowercase) of the SHA-256 of
  TEXT's UTF-8 bytes. Answer 201 {"code": CODE, "url": TEXT, "short": "/r/CODE"} for a new link, and
  200 with the same body when the URL was added before.
- `GET /r/CODE`: 302 with the header `location: TEXT` (the body may be empty), and count one visit.
  An unknown code is a 404.
- `GET /links/CODE`: 200 {"code": CODE, "url": TEXT, "visits": N}; an unknown code is a 404.
- `GET /links`: 200 {"links": [...]}, the same objects for every link, sorted by visits, most first,
  then by code.

Other paths are a 404 and other methods on these paths a 405. The 400, 404 and 405 answers have a JSON
body {"error": MESSAGE}.
""",
    example=f"""
    POST /links {{"url": "https://example.com/a?b=1"}}
        ->  201 {{"code": "{code(U1)}", "url": "https://example.com/a?b=1", "short": "/r/{code(U1)}"}}
    GET /r/{code(U1)}  ->  302, location: https://example.com/a?b=1
    GET /links/{code(U1)}  ->  200 {{"code": "{code(U1)}", "url": "https://example.com/a?b=1", "visits": 1}}
""",
    cases=[
        svc_case("links", [
            R("POST", "/links", {"url": U1}, status=201, json={"code": code(U1), "url": U1, "short": "/r/" + code(U1)}),
            R("POST", "/links", {"url": U2}, status=201, json={"code": code(U2), "url": U2, "short": "/r/" + code(U2)}),
            R("POST", "/links", {"url": U1}, status=200, json={"code": code(U1), "url": U1, "short": "/r/" + code(U1)}),
            R("POST", "/links", {"url": U3}, status=201, json={"code": code(U3), "url": U3, "short": "/r/" + code(U3)}),
            err("POST", "/links", 400, {"url": "ftp://x.org"}),
            err("POST", "/links", 400, {"url": "HTTP://x.org"}),
            err("POST", "/links", 400, {"url": "http:///path"}),
            err("POST", "/links", 400, {"url": "https://exa mple.com"}),
            err("POST", "/links", 400, {"url": "https://x.org/a\tb"}),
            err("POST", "/links", 400, {"url": "https://"}),
            err("POST", "/links", 400, {"url": 5}),
            err("POST", "/links", 400, "nope"),
            R("GET", "/r/" + code(U2), status=302, headers={"location": U2}),
            R("GET", "/r/" + code(U2), status=302, headers={"location": U2}),
            R("GET", "/r/" + code(U1), status=302, headers={"location": U1}),
            err("GET", "/r/00000000", 404),
            R("GET", "/links/" + code(U2), status=200, json={"code": code(U2), "url": U2, "visits": 2}),
            err("GET", "/links/zzzz", 404),
            R("GET", "/links", status=200, json={"links": [
                {"code": code(U2), "url": U2, "visits": 2}, {"code": code(U1), "url": U1, "visits": 1},
                {"code": code(U3), "url": U3, "visits": 0}]}),
            err("DELETE", "/links", 405),
            err("GET", "/elsewhere", 404),
        ]),
        svc_case("query host", [
            R("POST", "/links", {"url": "https://h?x"}, status=201,
              json={"code": code("https://h?x"), "url": "https://h?x", "short": "/r/" + code("https://h?x")}),
            err("POST", "/links", 400, {"url": "https://?x"}),
            err("POST", "/links", 400, {"url": "https://#x"}),
            R("GET", "/links", status=200, json={"links": [{"code": code("https://h?x"), "url": "https://h?x", "visits": 0}]}),
        ]),
    ],
)

# ---- 021 static files ---------------------------------------------------------------------------

PNG = gen_bytes(3000, 21)
PUB = {"public/index.html": "<h1>Hi</h1>\n", "public/css/site.css": "body{}\n", "public/my file.txt": "spaces\n",
       "public/.secret": "x", "public/data.json": '{"a": 1}\n', "public/notes.md": "md\n",
       "public/ünï.txt": "unicode\n", "public/docs/readme.txt": "docs\n", "public/.git/config": "x",
       "secret.txt": "TOP SECRET\n", "public/app.JS": "let a;\n", "public/noext": "n"}
PUBB = {"public/img/logo.PNG": base64.b64encode(PNG).decode()}


def static(path, status, body=None, ctype=None, **kw):
    exp = {"status": status}
    if body is not None:
        exp["body"] = body
    if ctype:
        exp["headers"] = {"content-type": ctype}
    if status >= 400:
        exp["json_keys"] = ERR
    exp.update(kw)
    return R("GET", path, **exp)


task(
    id="021-static-files", title="Safe static file server", group="service", difficulty="hard",
    tags=["service", "http", "files", "security", "paths"],
    drics_allow=SERVE_FILES,
    description="""
Serve the files under the folder `public` in the working directory.

`GET /static/PATH`: a query (from `?`) is ignored. PATH is percent-decoded (`%20` is a space, `%2e` a
`.`; a `%` not followed by two hex digits is a 400; the decoded bytes are UTF-8) and then split at `/`.
If a part is empty, `.` or `..`, or holds a `\\` or a NUL character, answer 400. If a part starts with
`.` (a hidden file or folder), or the file does not exist, or it is a folder, answer 404. Otherwise
answer 200 with the file's bytes and the `content-type` of its extension, compared without case:
`.html` text/html; charset=utf-8, `.css` text/css, `.js` text/javascript, `.json` application/json,
`.txt` text/plain; charset=utf-8, `.png` image/png, and application/octet-stream for any other or no
extension.

Any other path is a 404, and a method other than GET on `/static/...` a 405. The 400, 404 and 405
answers have a JSON body {"error": MESSAGE}. Never serve anything outside `public`.

In `handle` mode the response body is printed as text: the tests use only text files there.
""",
    example="""
    GET /static/index.html            ->  200 "<h1>Hi</h1>\\n", content-type: text/html; charset=utf-8
    GET /static/my%20file.txt         ->  200 "spaces\\n", content-type: text/plain; charset=utf-8
    GET /static/../secret.txt         ->  400 {"error": "bad path"}
    GET /static/.secret               ->  404 {"error": "not found"}
""",
    cases=[
        svc_case("files", [
            static("/static/index.html", 200, "<h1>Hi</h1>\n", "text/html"),
            static("/static/index.html?v=2", 200, "<h1>Hi</h1>\n", "text/html"),
            static("/static/css/site.css", 200, "body{}\n", "text/css"),
            static("/static/my%20file.txt", 200, "spaces\n", "text/plain"),
            static("/static/%C3%BCn%C3%AF.txt", 200, "unicode\n", "text/plain"),
            static("/static/data.json", 200, None, "application/json", json={"a": 1}),
            static("/static/notes.md", 200, "md\n", "application/octet-stream"),
            static("/static/app.JS", 200, "let a;\n", "text/javascript"),
            static("/static/noext", 200, "n", "application/octet-stream"),
            static("/static/docs/readme.txt", 200, "docs\n", "text/plain"),
            static("/static/../secret.txt", 400),
            static("/static/%2e%2e/secret.txt", 400),
            static("/static/css/..%2f..%2fsecret.txt", 400),
            static("/static/css/%2E%2E/%2E%2E/secret.txt", 400),
            static("/static/./index.html", 400),
            static("/static/", 400),
            static("/static//index.html", 400),
            static("/static/a%zz", 400),
            static("/static/a%2", 400),
            static("/static/a%00b", 400),
            static("/static/css%5csite.css", 400),
            static("/static/.secret", 404),
            static("/static/.git/config", 404),
            static("/static/docs", 404),
            static("/static/nope.txt", 404),
            static("/index.html", 404),
            static("/secret.txt", 404),
            err("POST", "/static/index.html", 405, "x"),
            err("DELETE", "/static/index.html", 405),
        ], files=PUB),
        svc_case("binary file", [
            static("/static/img/logo.PNG", 200, None, "image/png", body_b64=base64.b64encode(PNG).decode()),
        ], files=PUB, files_b64=PUBB, serve_only=True),
    ],
)

# ---- 022 search API -----------------------------------------------------------------------------


def books():
    rnd = random.Random(22)
    words = ["Night", "River", "Café", "Society", "Dragon", "Code", "Garden", "Silent", "Star", "the", "of", "Rust"]
    authors = ["Ann Lee", "Bo Chen", "Cy Díaz", "Di Ono", "Ed Park"]
    tags = ["fiction", "sci-fi", "history", "poetry", "crime"]
    out = []
    for i in range(1, 61):
        out.append({"id": i, "title": " ".join(rnd.sample(words, rnd.randint(1, 4))),
                    "author": rnd.choice(authors), "year": rnd.randint(1950, 2026),
                    "tags": rnd.sample(tags, rnd.randint(0, 3))})
    out[4]["title"] = "Café Society"
    rnd.shuffle(out)
    return out


BOOKS = books()


def search(params):
    q = params.get("q") or None
    au = params.get("author") or None
    tag = params.get("tag") or None
    limit = int(params.get("limit") or 10)
    offset = int(params.get("offset") or 0)

    def low(s):
        return "".join(c.lower() if "A" <= c <= "Z" else c for c in s)
    hits = [b for b in BOOKS if (q is None or low(q) in low(b["title"])) and (au is None or low(au) == low(b["author"]))
            and (tag is None or tag in b["tags"])]
    hits.sort(key=lambda b: (b["year"], b["id"]))
    page = hits[offset:offset + limit]
    nxt = None
    if offset + limit < len(hits):
        nxt = {k: v for k, v in (("q", q), ("author", au), ("tag", tag)) if v}
        nxt.update(limit=str(limit), offset=str(offset + limit))
    return {"total": len(hits), "items": [{"id": b["id"], "title": b["title"], "year": b["year"]} for b in page]}, nxt


def S(query, params):
    body, nxt = search(params)
    return R("GET", "/search" + query, status=200, json_has={"total": body["total"], "items": body["items"]},
             check="next_link", next_query=nxt)


task(
    id="022-search-api", title="Search API with pagination", group="service", difficulty="hard",
    tags=["service", "http", "query-strings", "pagination", "json"],
    drics_allow=SERVE_FILES,
    description="""
A search API over the books in `books.json`, in the working directory, read when the program starts:
an array of {"id": INT, "title": TEXT, "author": TEXT, "year": INT, "tags": [TEXT, ...]}.

`GET /search` takes these query parameters, decoded as a form is (`+` is a space, `%XX` a byte of UTF-8
text). An empty value counts as not given; when a parameter is given twice, the first one counts;
unknown parameters are ignored.
- `q`: only books whose title contains q, ignoring case (the tests change the case of ASCII letters only);
- `author`: only books whose author is equal to it, ignoring case in the same way;
- `tag`: only books that have this tag (exact);
- `limit`: an integer from 1 to 50, 10 by default; anything else is a 400;
- `offset`: an integer, 0 or more, 0 by default; anything else is a 400.

The matching books are sorted by year, then id. Answer 200 {"total": N, "items": [{"id": ID, "title":
TITLE, "year": YEAR}, ...], "next": LINK}: N counts every match, `items` holds the page from `offset`,
at most `limit` books, and `next` is `null` when offset + limit ≥ N, else a link to the next page:
`/search?` followed by the parameters `q`, `author` and `tag` that were given, and `limit` and
`offset` = offset + limit, encoded as a form (the tests decode it, so the order and the encoding of the
parameters is free).

Other paths are a 404, and other methods on `/search` a 405. The 400, 404 and 405 answers have a JSON
body {"error": MESSAGE}.
""",
    example="""
    GET /search?q=night&limit=2   ->  200 {"total": 5, "items": [{"id": 12, "title": "Silent Night", "year": 1961},
                                         {"id": 3, "title": "Night River", "year": 1974}],
                                         "next": "/search?q=night&limit=2&offset=2"}
""",
    cases=[
        svc_case("search", [
            S("", {}),
            S("?limit=50", {"limit": "50"}),
            S("?q=night", {"q": "night"}),
            S("?q=NIGHT+river&limit=3", {"q": "NIGHT river", "limit": "3"}),
            S("?q=caf%C3%A9", {"q": "café"}),
            S("?q=CAF%C3%A9", {"q": "CAFé"}),
            S("?author=ann+lee&limit=4&offset=4", {"author": "ann lee", "limit": "4", "offset": "4"}),
            S("?author=Cy%20D%C3%ADaz", {"author": "Cy Díaz"}),
            S("?tag=sci-fi&limit=5&offset=5", {"tag": "sci-fi", "limit": "5", "offset": "5"}),
            S("?tag=Sci-Fi", {"tag": "Sci-Fi"}),
            S("?q=&tag=poetry&author=", {"tag": "poetry"}),
            S("?q=the&q=zzz&x=1", {"q": "the"}),
            S("?offset=59&limit=1", {"offset": "59", "limit": "1"}),
            S("?offset=1000", {"offset": "1000"}),
            S("?q=the+&tag=fiction&limit=2&offset=1", {"q": "the ", "tag": "fiction", "limit": "2", "offset": "1"}),
            err("GET", "/search?limit=0", 400),
            err("GET", "/search?limit=51", 400),
            err("GET", "/search?limit=ten", 400),
            err("GET", "/search?offset=-1", 400),
            err("GET", "/search?offset=1.5", 400),
            err("POST", "/search", 405, "{}"),
            err("GET", "/books", 404),
        ], files={"books.json": json.dumps(BOOKS, ensure_ascii=False, indent=1)}),
    ],
)
