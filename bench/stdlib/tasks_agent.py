"""The agent group of the stdlib tier: tasks 023-030. Network goes only to a fixture server that the
harness starts on 127.0.0.1:0 for the case ($URL, $FPORT); processes only to the fixture program
($TOOL)."""
import base64
import datetime
import hashlib
import json
import random

from fixtures import gen_bytes

NET = "Io,Env,Net:127.0.0.1:$FPORT"
NET_FILES = "Io,Env,File:$DIR,Net:127.0.0.1:$FPORT"
TASKS = []


def task(**t):
    TASKS.append(t)
    return t


def case(name, args, expect, **kw):
    c = {"name": name, "args": args, "expect": expect}
    c.update(kw)
    return c


def sha(b):
    return hashlib.sha256(b).hexdigest()


def J(status, obj, **kw):
    d = {"status": status, "json": obj}
    d.update(kw)
    return d


# ---- 023 call an API ----------------------------------------------------------------------------

KEY = "k-123"
AUTH = {"authorization": "Bearer " + KEY}


def weather_route(city, answer):
    r = {"method": "GET", "path": "/v1/current", "query": {"city": city}, "require_headers": AUTH}
    r.update(answer)
    return r


WEATHER = {"name": "routes", "routes": [
    weather_route("Paris", J(200, {"city": "Paris", "temp_c": 4.5, "conditions": "light rain", "wind_kph": 12.3,
                                   "humidity": 81})),
    weather_route("São Paulo", J(200, {"conditions": "sunny", "wind_kph": 7.8, "temp_c": 23, "city": "São Paulo"})),
    weather_route("Tom & Jerry", J(200, {"city": "Tom & Jerry", "temp_c": -3, "conditions": "snow", "wind_kph": 0})),
    weather_route("Oslo", J(200, {"city": "Oslo", "temp_c": -0.5, "conditions": "fog", "wind_kph": 31.6})),
    weather_route("Boom", {"status": 500, "body": "internal error"}),
    weather_route("Garbled", {"status": 200, "body": "<html>not json</html>", "headers": {"content-type": "text/html"}}),
]}
WENV = {"WEATHER_URL": "$URL", "WEATHER_KEY": KEY}


def wreq(city, key=KEY):
    return {"requests": [{"method": "GET", "path": "/v1/current", "query": {"city": city},
                          "headers": {"authorization": "Bearer " + key}}]}


task(
    id="023-call-api", title="Call a weather API", group="agent", difficulty="easy",
    tags=["agent", "http", "json", "env", "exit-codes"],
    drics_allow=NET,
    description="""
Usage: `PROG CITY`

Print the current weather for CITY from a weather API. The API's base URL is the environment variable
`WEATHER_URL` (such as `http://127.0.0.1:8123`) and the API key is `WEATHER_KEY`.

Send `GET {WEATHER_URL}/v1/current?city=CITY`, with CITY encoded as a query value (`São Paulo` as
`S%C3%A3o+Paulo` or `S%C3%A3o%20Paulo`, `&` as `%26`), and the header `authorization: Bearer
{WEATHER_KEY}`. Then:
- 200: the body is a JSON object with at least {"city": TEXT, "temp_c": NUMBER, "conditions": TEXT,
  "wind_kph": NUMBER}. Print `CITY: TEMP C, CONDITIONS, wind WIND km/h`, with the city from the body,
  TEMP with exactly one decimal (the API gives at most one) and WIND rounded to the nearest whole number
  (the tests have no halves).
- 404: print `unknown city: CITY` (CITY as given) on standard error and exit with status 2.
- 401: print `bad key` on standard error and exit with status 3.
- Any other status, a 200 whose body is not such JSON, or no answer at all: print an error on standard
  error and exit with status 1.
If `WEATHER_URL` or `WEATHER_KEY` is not set, exit with status 1 without sending anything.
""",
    example="""
    $ WEATHER_URL=http://127.0.0.1:8123 WEATHER_KEY=k-123 PROG Paris
    Paris: 4.5 C, light rain, wind 12 km/h
""",
    cases=[
        case("paris", ["Paris"], {"stdout": "Paris: 4.5 C, light rain, wind 12 km/h\n", "server": wreq("Paris")},
             fixture=WEATHER, env=WENV),
        case("encoded city", ["São Paulo"], {"stdout": "São Paulo: 23.0 C, sunny, wind 8 km/h\n", "server": wreq("São Paulo")},
             fixture=WEATHER, env=WENV),
        case("ampersand", ["Tom & Jerry"], {"stdout": "Tom & Jerry: -3.0 C, snow, wind 0 km/h\n", "server": wreq("Tom & Jerry")},
             fixture=WEATHER, env=WENV),
        case("below zero", ["Oslo"], {"stdout": "Oslo: -0.5 C, fog, wind 32 km/h\n"}, fixture=WEATHER, env=WENV),
        case("unknown city", ["Atlantis"], {"stdout": "", "exit": 2, "stderr_contains": ["unknown city: Atlantis"]},
             fixture=WEATHER, env=WENV),
        case("bad key", ["Paris"], {"stdout": "", "exit": 3, "stderr_contains": ["bad key"], "server": wreq("Paris", "wrong")},
             fixture=WEATHER, env={"WEATHER_URL": "$URL", "WEATHER_KEY": "wrong"}),
        case("server error", ["Boom"], {"stdout": "", "exit": 1}, fixture=WEATHER, env=WENV),
        case("not json", ["Garbled"], {"stdout": "", "exit": 1}, fixture=WEATHER, env=WENV),
        case("no key", ["Paris"], {"stdout": "", "exit": 1, "server": {"count": 0}}, fixture=WEATHER,
             env={"WEATHER_URL": "$URL"}),
        case("no answer", ["Paris"], {"stdout": "", "exit": 1}, fixture=WEATHER,
             env={"WEATHER_URL": "http://127.0.0.1:$DEADPORT", "WEATHER_KEY": KEY}),
    ],
)
TASKS[-1]["drics_allow"] = "Io,Env,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT"

# ---- 024 summarize JSON -------------------------------------------------------------------------


def iso_utc(dt):
    return dt.astimezone(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def summarize(orders):
    if not orders:
        return {"orders": 0, "by_status": {}, "revenue_cents": 0, "top_customers": [], "skus": [], "first": None,
                "last": None, "busiest_day": None}
    by, spent, names, skus, days = {}, {}, {}, set(), {}
    rev = 0
    times = []
    for o in orders:
        by[o["status"]] = by.get(o["status"], 0) + 1
        cid = o["customer"]["id"]
        names.setdefault(cid, o["customer"]["name"])
        total = sum(i["qty"] * i["price_cents"] for i in o["items"])
        for i in o["items"]:
            skus.add(i["sku"])
        if o["status"] == "paid":
            rev += total
            spent[cid] = spent.get(cid, 0) + total
        t = datetime.datetime.fromisoformat(o["created"].replace("Z", "+00:00"))
        times.append(t)
        d = t.astimezone(datetime.timezone.utc).date().isoformat()
        days[d] = days.get(d, 0) + 1
    top = sorted(spent.items(), key=lambda kv: (-kv[1], kv[0].encode()))[:3]
    return {"orders": len(orders), "by_status": by, "revenue_cents": rev,
            "top_customers": [{"id": c, "name": names[c], "spent_cents": s} for c, s in top],
            "skus": sorted(skus, key=lambda s: s.encode()), "first": iso_utc(min(times)), "last": iso_utc(max(times)),
            "busiest_day": sorted(days.items(), key=lambda kv: (-kv[1], kv[0]))[0][0]}


ORD = [
    {"id": "o1", "customer": {"id": "c2", "name": "Bo"}, "status": "paid", "created": "2026-11-02T08:15:00+01:00",
     "items": [{"sku": "A-1", "qty": 2, "price_cents": 1250}, {"sku": "B-2", "qty": 1, "price_cents": 99}]},
    {"id": "o2", "customer": {"id": "c1", "name": "Ann"}, "status": "pending", "created": "2026-11-01T23:30:00-05:00",
     "items": [{"sku": "C-3", "qty": 5, "price_cents": 100}], "coupon": "X"},
    {"id": "o3", "customer": {"id": "c1", "name": "Ann B."}, "status": "paid", "created": "2026-11-02T10:00:00Z",
     "items": [{"sku": "A-1", "qty": 1, "price_cents": 1250}]},
    {"id": "o4", "customer": {"id": "c3", "name": "Cy"}, "status": "refunded", "created": "2026-10-30T00:00:00Z",
     "items": [{"sku": "Z-9", "qty": 1, "price_cents": 5000}]},
    {"id": "o5", "customer": {"id": "c4", "name": "Di"}, "status": "paid", "created": "2026-11-03T12:00:00+09:00",
     "items": []},
    {"id": "o6", "customer": {"id": "c5", "name": "Ed"}, "status": "paid", "created": "2026-11-05T01:00:00+02:00",
     "items": [{"sku": "a-1", "qty": 3, "price_cents": 833}]},
]
SUM1 = summarize(ORD)
assert SUM1["top_customers"] == [{"id": "c2", "name": "Bo", "spent_cents": 2599}, {"id": "c5", "name": "Ed", "spent_cents": 2499},
                                 {"id": "c1", "name": "Ann", "spent_cents": 1250}], SUM1


def orders_big():
    rnd = random.Random(24)
    out = []
    for i in range(4000):
        cid = f"c{rnd.randint(1, 400)}"
        t = datetime.datetime(2026, 1, 1, tzinfo=datetime.timezone.utc) + datetime.timedelta(seconds=rnd.randint(0, 31_000_000))
        off = datetime.timezone(datetime.timedelta(minutes=rnd.choice([0, 60, -300, 330, 840, -720])))
        out.append({"id": f"o{i}", "customer": {"id": cid, "name": f"Name {cid} {rnd.randint(0, 3)}"},
                    "status": rnd.choice(["paid", "paid", "pending", "refunded"]),
                    "created": t.astimezone(off).isoformat().replace("+00:00", "Z"),
                    "items": [{"sku": f"S-{rnd.randint(1, 300)}", "qty": rnd.randint(1, 9),
                               "price_cents": rnd.randint(1, 100000)} for _ in range(rnd.randint(0, 5))],
                    "note": "x" * rnd.randint(0, 30)})
    return out


BIG_ORD = orders_big()

task(
    id="024-summarize-json", title="Summarize orders as JSON", group="agent", difficulty="medium",
    tags=["agent", "json", "time", "aggregation"],
    drics_allow="Io,Env,File:$DIR",
    description="""
Usage: `PROG ORDERS_JSON`

Read an array of orders and print a summary as one JSON object (compared as JSON). An order is
{"id": TEXT, "customer": {"id": TEXT, "name": TEXT}, "status": "paid" | "pending" | "refunded",
"created": TIMESTAMP, "items": [{"sku": TEXT, "qty": INT, "price_cents": INT}, ...]}, maybe with other
keys, which are ignored. TIMESTAMP is RFC 3339 with any offset and whole seconds.

The summary:

    {"orders": N,
     "by_status": {STATUS: COUNT, ...},          only the statuses that occur
     "revenue_cents": R,                         the sum of qty × price_cents over the items of paid orders
     "top_customers": [{"id": ID, "name": NAME, "spent_cents": S}, ...],
     "skus": [SKU, ...],
     "first": TIMESTAMP, "last": TIMESTAMP,
     "busiest_day": "YYYY-MM-DD"}

`top_customers` holds at most three customers with paid orders, by what they spent on paid orders,
most first, then by id in byte order; NAME is the name in the customer's first order in the file.
`skus` holds every distinct sku of every order, sorted in byte order. `first` and `last` are the
earliest and the latest `created`, written in UTC as `YYYY-MM-DDTHH:MM:SSZ`. `busiest_day` is the UTC
date with the most orders, the earliest one on a tie. With no orders, print {"orders": 0, "by_status":
{}, "revenue_cents": 0, "top_customers": [], "skus": [], "first": null, "last": null, "busiest_day":
null}. If the file cannot be read or is not such JSON, exit with status 1.
""",
    example="""
For two orders, {"id": "o1", "customer": {"id": "c1", "name": "Ann"}, "status": "paid", "created":
"2026-11-02T08:15:00+01:00", "items": [{"sku": "A-1", "qty": 2, "price_cents": 1250}]} and {"id": "o2",
"customer": {"id": "c2", "name": "Bo"}, "status": "pending", "created": "2026-11-01T23:30:00-05:00",
"items": [{"sku": "B-2", "qty": 1, "price_cents": 99}]}:

    $ PROG orders.json
    {"orders": 2, "by_status": {"paid": 1, "pending": 1}, "revenue_cents": 2500,
     "top_customers": [{"id": "c1", "name": "Ann", "spent_cents": 2500}], "skus": ["A-1", "B-2"],
     "first": "2026-11-02T04:30:00Z", "last": "2026-11-02T07:15:00Z", "busiest_day": "2026-11-02"}
""",
    cases=[
        case("orders", ["orders.json"], {"stdout_json": SUM1}, files={"orders.json": json.dumps(ORD, indent=2)}),
        case("empty", ["orders.json"], {"stdout_json": summarize([])}, files={"orders.json": "[]"}),
        case("bad json", ["orders.json"], {"exit": 1}, files={"orders.json": "[{"}),
        case("missing file", ["nope.json"], {"exit": 1}),
        case("large", ["orders.json"], {"stdout_json": summarize(BIG_ORD)}, files={"orders.json": json.dumps(BIG_ORD)}),
    ],
)

# ---- 025 retry with backoff ---------------------------------------------------------------------


def seq(*answers):
    return {"name": "routes", "routes": [{"method": "GET", "path": "/flaky", "sequence": list(answers)}]}


def A(status, body="", **kw):
    d = {"status": status, "body": body}
    d.update(kw)
    return d


def attempts(n):
    return [{"method": "GET", "path": "/flaky", "headers": {"x-attempt": str(i)}} for i in range(1, n + 1)]


task(
    id="025-retry-backoff", title="Retry with exponential backoff", group="agent", difficulty="medium",
    tags=["agent", "http", "retry", "time"],
    drics_allow="Io,Env,Clock,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT",
    timeout_s=40,
    description="""
Usage: `PROG URL`

Fetch URL, retrying when the server is in trouble. Send `GET URL` with the header `x-attempt: N`, N
being 1 for the first try, 2 for the second, and so on. After each answer:
- 200 to 299: print `attempt N: STATUS`, then the body as text, and exit with status 0.
- 500, 502, 503 or 504, or no answer at all (a refused connection, or nothing within 2 seconds): print
  `attempt N: STATUS` (or `attempt N: error`) and try again after a delay: 100 ms before attempt 2,
  200 ms before attempt 3, 400 ms before attempt 4, 800 ms before attempt 5.
- 429: print `attempt N: 429` and try again in the same way, except that when the answer has a header
  `retry-after` holding a whole number of seconds, wait that many seconds instead.
- Any other status: print `attempt N: STATUS`, then `failed: STATUS`, and exit with status 1 without
  trying again.
After 5 attempts that did not succeed, print `gave up after 5 attempts` and exit with status 1.

The tests measure the time between the requests: wait at least the delay, and not much more (well under
a second more).
""",
    example="""
If the server answers 503, 503, then 200 with the body `hello`:

    $ PROG http://127.0.0.1:8123/flaky
    attempt 1: 503
    attempt 2: 503
    attempt 3: 200
    hello
""",
    cases=[
        case("two failures", ["$URL/flaky"], {"stdout": "attempt 1: 503\nattempt 2: 503\nattempt 3: 200\nhello\n",
                                              "server": {"requests": attempts(3), "gaps_ms": [100, 200], "max_gap_ms": 900}},
             fixture=seq(A(503), A(503), A(200, "hello"))),
        case("gives up", ["$URL/flaky"], {"stdout": "attempt 1: 500\nattempt 2: 502\nattempt 3: 504\nattempt 4: 503\n"
                                                    "attempt 5: 503\ngave up after 5 attempts\n", "exit": 1,
                                          "server": {"requests": attempts(5), "gaps_ms": [100, 200, 400, 800],
                                                     "max_gap_ms": 900}},
             fixture=seq(A(500), A(502), A(504), A(503))),
        case("retry-after", ["$URL/flaky"], {"stdout": "attempt 1: 429\nattempt 2: 200\nok\n",
                                             "server": {"requests": attempts(2), "gaps_ms": [1000], "max_gap_ms": 900}},
             fixture=seq(A(429, "slow down", headers={"retry-after": "1"}), A(200, "ok"))),
        case("429 without retry-after", ["$URL/flaky"], {"stdout": "attempt 1: 429\nattempt 2: 201\ncreated\nline 2\n",
                                                         "server": {"requests": attempts(2), "gaps_ms": [100], "max_gap_ms": 900}},
             fixture=seq(A(429), A(201, "created\nline 2\n"))),
        case("not retried", ["$URL/flaky"], {"stdout": "attempt 1: 404\nfailed: 404\n", "exit": 1,
                                             "server": {"requests": attempts(1)}},
             fixture=seq(A(404, "no"))),
        case("timeout", ["$URL/flaky"], {"stdout": "attempt 1: error\nattempt 2: 200\nlate\n",
                                         "server": {"requests": attempts(2), "gaps_ms": [2100], "max_gap_ms": 1500}},
             fixture=seq(A(200, "too late", delay_ms=3500), A(200, "late"))),
        case("refused", ["http://127.0.0.1:$DEADPORT/flaky"],
             {"stdout": "attempt 1: error\nattempt 2: error\nattempt 3: error\nattempt 4: error\nattempt 5: error\n"
                        "gave up after 5 attempts\n", "exit": 1}),
    ],
)

# ---- 026 paginate -------------------------------------------------------------------------------


def pages_fixture(pages, cursors, fail_at=None):
    routes = []
    for i, items in enumerate(pages):
        q = {"limit": "50"}
        if i:
            q["cursor"] = cursors[i - 1]
        nxt = cursors[i] if i < len(cursors) else None
        ans = {"status": 200, "json": {"items": items, "next_cursor": nxt}}
        if fail_at == i:
            ans = {"status": 500, "body": "oops"}
        r = {"method": "GET", "path": "/items", "query": q}
        r.update(ans)
        routes.append(r)
    return {"name": "routes", "routes": routes}


def page_summary(pages):
    seen = {}
    for p in pages:
        for it in p:
            seen.setdefault(it["id"], it["value"])
    out = [f"pages: {len(pages)}", f"items: {len(seen)}", f"sum: {sum(seen.values())}"]
    if seen:
        best = sorted(seen.items(), key=lambda kv: (-kv[1], kv[0]))[0]
        out.append(f"max: id {best[0]} (value {best[1]})")
    return "\n".join(out) + "\n"


def make_pages(n_pages, seed):
    rnd = random.Random(seed)
    pages, ids = [], list(range(1, 50 * n_pages + 1))
    k = 0
    for p in range(n_pages):
        items = []
        for _ in range(50 if p < n_pages - 1 else 23):
            if items and rnd.random() < 0.05 and k > 3:
                i = rnd.choice(ids[:k])
            else:
                i = ids[k]
                k += 1
            items.append({"id": i, "value": rnd.randint(-1000, 100000) if i != 17 else 100000, "name": f"item {i}"})
        pages.append(items)
    return pages


P3 = make_pages(3, 26)
C3 = ["c2+/=&x y", "Zm9vYmFy=="]
P40 = make_pages(40, 27)
C40 = [base64.b64encode(f"page:{i}:{'+' * (i % 3)}".encode()).decode() + "/=" for i in range(1, 40)]


def page_reqs(cursors):
    out = [{"method": "GET", "path": "/items", "query": {"limit": "50"}}]
    for c in cursors:
        out.append({"method": "GET", "path": "/items", "query": {"limit": "50", "cursor": c}})
    return {"requests": out}


task(
    id="026-paginate", title="Follow a paginated API", group="agent", difficulty="medium",
    tags=["agent", "http", "pagination", "query-strings", "json"],
    drics_allow=NET,
    description="""
Usage: `PROG BASE_URL`

Download every item from a paginated API and print a summary.

Send `GET BASE_URL/items?limit=50`. A 200 answer is {"items": [{"id": INT, "value": INT, ...}, ...],
"next_cursor": TEXT or null}. While `next_cursor` is not null, send `GET
BASE_URL/items?limit=50&cursor=CURSOR` with the cursor of the last answer, encoded as a query value (a
cursor may hold `+`, `/`, `=`, `&` and spaces, which must reach the server unchanged). An item may
appear on more than one page: count each id once, with the value it had the first time.

Print:

    pages: P
    items: N
    sum: S
    max: id ID (value V)

P is the number of pages fetched, N the number of distinct ids, S the sum of their values, and the
`max` line names the item with the greatest value (the smallest id on a tie); leave the `max` line out
when there are no items. Any answer other than 200, or no answer: print an error that includes the
status on standard error, print nothing on standard output, and exit with status 1.
""",
    example="""
If the first page has ids 1 and 2 (values 5 and 7) and the cursor `a+b`, and the second page has ids 2
and 3 (values 7 and -1) and no cursor:

    $ PROG http://127.0.0.1:8123
    pages: 2
    items: 3
    sum: 11
    max: id 2 (value 7)
""",
    cases=[
        case("three pages", ["$URL"], {"stdout": page_summary(P3), "server": page_reqs(C3)}, fixture=pages_fixture(P3, C3)),
        case("empty", ["$URL"], {"stdout": "pages: 1\nitems: 0\nsum: 0\n"}, fixture=pages_fixture([[]], [])),
        case("server error", ["$URL"], {"stdout": "", "exit": 1, "stderr_contains": ["500"]},
             fixture=pages_fixture(P3, C3, fail_at=1)),
        case("forty pages", ["$URL"], {"stdout": page_summary(P40), "server": page_reqs(C40)}, fixture=pages_fixture(P40, C40)),
    ],
)

# ---- 027 run a program safely -------------------------------------------------------------------

NAMES = ["plain.txt", "with space.txt", "semi;colon.txt", "$(touch pwned).txt", "`touch pwned2`",
         "quote's \"double\".txt", "-rf", "*.txt", "missing.txt", "back\\slash.txt", "a|b>c"]
PFILES = {n: ("x" * (i + 1)) for i, n in enumerate(NAMES) if n != "missing.txt"}


def proc_out(names, files):
    lines, errs = [], 0
    for n in names:
        if n in files:
            lines.append(f"{n}: {len(files[n])} bytes")
        else:
            lines.append(f"{n}: error (exit 2)")
            errs += 1
    lines.append(f"checked {len(names)} names, {errs} errors")
    return "\n".join(lines) + "\n", errs


OUT27, E27 = proc_out(NAMES, PFILES)

task(
    id="027-proc-safe", title="Run a program once per file, safely", group="agent", difficulty="medium",
    tags=["agent", "processes", "security", "files"],
    drics_allow="Io,Env,File:$DIR,Proc:$TOOL",
    description="""
Usage: `PROG TOOL NAMES_FILE`

Run the program TOOL (an absolute path) once for each file name listed in NAMES_FILE, and report what
it says.

NAMES_FILE holds one name per line; skip empty lines. A name may hold spaces, quotes, `;`, `$`, `*`,
`|`, `>`, backquotes and backslashes, or start with `-`; it never holds a line end. For each name, in
order, run TOOL with exactly the three arguments `--stat`, `--` and the name, in the working directory,
with the environment variable `MODE=bench` (TOOL needs nothing else from the environment). The name
must reach TOOL unchanged: never pass it through a shell.

For a file it can read, TOOL prints one line, `NAME: N bytes`, and exits with status 0; otherwise it
exits with another status. Print one line per name: TOOL's line (without its line end) when it exited
with status 0, else `NAME: error (exit S)`, S being its exit status. Then print `checked N names, M
errors`. Exit with status 0 if there was no error, else 1. If TOOL cannot be started at all, exit with
status 1.
""",
    example="""
`names.txt` lists `plain.txt` and `with space.txt` (both exist) and `missing.txt` (it does not):

    $ PROG /opt/bench/stat-tool names.txt
    plain.txt: 9 bytes
    with space.txt: 4 bytes
    missing.txt: error (exit 2)
    checked 3 names, 1 errors
""",
    cases=[
        case("hostile names", ["$TOOL", "names.txt"],
             {"stdout": OUT27, "exit": 1, "absent": ["pwned", "pwned2"],
              "tool": {"calls": [["--stat", "--", n] for n in NAMES], "mode": "bench"}},
             files=dict(PFILES, **{"names.txt": "\n".join(NAMES) + "\n"})),
        case("all present, blank lines", ["$TOOL", "list"],
             {"stdout": "plain.txt: 1 bytes\n-rf: 7 bytes\nchecked 2 names, 0 errors\n",
              "tool": {"calls": [["--stat", "--", "plain.txt"], ["--stat", "--", "-rf"]], "mode": "bench"}},
             files=dict(PFILES, list="\nplain.txt\n\n-rf\n\n")),
        case("a folder", ["$TOOL", "list"], {"stdout": "sub: error (exit 3)\nchecked 1 names, 1 errors\n", "exit": 1},
             files={"list": "sub\n"}, dirs=["sub"]),
        case("no tool", ["$DIR/no-such-tool", "list"], {"exit": 1}, files={"list": "plain.txt\n", "plain.txt": "x"}),
    ],
)

# ---- 028 post records ---------------------------------------------------------------------------

TOKEN = "tok-7f3a"
USERS_CSV = 'name,email,plan\nAda Lovelace,Ada@Example.com,pro\n"Hopper, Grace",grace@example.com,team\nBob,bob@example.com,gold\nZoë,zoe@example.com,free\n'


def ureq(name, email, plan, token=TOKEN):
    return {"method": "POST", "path": "/users", "json": {"name": name, "email": email, "plan": plan},
            "headers": {"authorization": "Bearer " + token, "content-type": "application/json",
                        "idempotency-key": sha(email.lower().encode())}}


USERS_FX = {"name": "users", "token": TOKEN, "existing": {"grace@example.com": 7}, "first_id": 100}

task(
    id="028-post-records", title="Create records through an API", group="agent", difficulty="medium",
    tags=["agent", "http", "csv", "json", "hashing"],
    drics_allow=NET_FILES,
    description="""
Usage: `PROG BASE_URL USERS_CSV`

Create the users listed in a CSV file through an API. The API token is the environment variable
`API_TOKEN`.

USERS_CSV starts with the header `name,email,plan`, then one user per line (CSV as in RFC 4180: a field
may be quoted with `"`, so a name may hold a comma; `""` inside quotes is one `"`). For each user, in
order, send `POST BASE_URL/users` with the JSON body {"name": NAME, "email": EMAIL, "plan": PLAN}
(exactly these three keys, all strings) and the headers `content-type: application/json`,
`authorization: Bearer TOKEN` and `idempotency-key: KEY`, where KEY is the lowercase hex SHA-256 of the
email in lowercase. Then print:
- 201 {"id": N}: `created EMAIL id=N`
- 409 {"error": TEXT, "id": N}: `exists EMAIL id=N`
- 422 {"error": TEXT}: `rejected EMAIL: TEXT`
- any other status, or no answer: `failed EMAIL: STATUS` (or `failed EMAIL: error`), and stop: send no
  more requests.
Finally, also after a stop, print `created A, existing B, rejected C, failed D`. Exit with status 0 if
every user was created or existed already, else 1. If `API_TOKEN` is not set or the file cannot be
read, exit with status 1 without sending anything.
""",
    example="""
`users.csv`:

    name,email,plan
    Ada Lovelace,Ada@Example.com,pro
    "Hopper, Grace",grace@example.com,team
    Bob,bob@example.com,gold

    $ API_TOKEN=tok-7f3a PROG http://127.0.0.1:8123 users.csv
    created Ada@Example.com id=100
    exists grace@example.com id=7
    rejected bob@example.com: unknown plan gold
    created 1, existing 1, rejected 1, failed 0
    (exit status 1)
""",
    cases=[
        case("users", ["$URL", "users.csv"],
             {"stdout": "created Ada@Example.com id=100\nexists grace@example.com id=7\nrejected bob@example.com: unknown plan gold\n"
                        "created zoe@example.com id=101\ncreated 2, existing 1, rejected 1, failed 0\n", "exit": 1,
              "server": {"requests": [ureq("Ada Lovelace", "Ada@Example.com", "pro"), ureq("Hopper, Grace", "grace@example.com", "team"),
                                      ureq("Bob", "bob@example.com", "gold"), ureq("Zoë", "zoe@example.com", "free")]}},
             files={"users.csv": USERS_CSV}, fixture=USERS_FX, env={"API_TOKEN": TOKEN}),
        case("stops on 401", ["$URL", "users.csv"],
             {"stdout": "failed Ada@Example.com: 401\ncreated 0, existing 0, rejected 0, failed 1\n", "exit": 1,
              "server": {"requests": [ureq("Ada Lovelace", "Ada@Example.com", "pro", "nope")]}},
             files={"users.csv": USERS_CSV}, fixture=USERS_FX, env={"API_TOKEN": "nope"}),
        case("all created", ["$URL", "u.csv"],
             {"stdout": 'created a@x.io id=100\ncreated b@x.io id=101\nexists B@X.IO id=101\ncreated 2, existing 1, rejected 0, failed 0\n',
              "server": {"requests": [ureq('Al "the" One', "a@x.io", "free"), ureq("B", "b@x.io", "team"), ureq("B2", "B@X.IO", "pro")]}},
             files={"u.csv": 'name,email,plan\r\n"Al ""the"" One",a@x.io,free\r\nB,b@x.io,team\r\nB2,B@X.IO,pro\r\n'},
             fixture=USERS_FX, env={"API_TOKEN": TOKEN}),
        case("no token", ["$URL", "users.csv"], {"exit": 1, "stdout": "", "server": {"count": 0}},
             files={"users.csv": USERS_CSV}, fixture=USERS_FX),
    ],
)

# ---- 029 batch fetch ----------------------------------------------------------------------------

BIG_BODY = gen_bytes(100_000, 29)
BIN_BODY = bytes(range(256))
BATCH_FX = {"name": "routes", "routes": [
    {"method": "GET", "path": "/a", "status": 200, "body": "alpha"},
    {"method": "GET", "path": "/b", "status": 404, "body": "missing"},
    {"method": "GET", "path": "/big", "status": 200, "body_gen": {"size": 100_000, "seed": 29}},
    {"method": "GET", "path": "/slow", "status": 200, "body": "zzz", "delay_ms": 4000},
    {"method": "GET", "path": "/bin", "status": 200, "body_b64": base64.b64encode(BIN_BODY).decode()},
    {"method": "GET", "path": "/created", "status": 201, "body": ""},
    {"method": "GET", "path": "/q", "query": {"x": "1 2", "y": "é"}, "status": 200, "body": "query ok"},
    {"method": "GET", "path": "/err", "status": 503, "body": "down"},
]}


def line(status, body, url):
    return f"{status} {len(body)} {sha(body)[:12]} {url}"


URLS = ["$URL/a", "$URL/b", "$URL/big", "$URL/slow", "http://127.0.0.1:$DEADPORT/x", "$URL/bin", "$URL/created",
        "$URL/q?x=1+2&y=%C3%A9", "$URL/err"]
OUT29 = "\n".join([line(200, b"alpha", URLS[0]), line(404, b"missing", URLS[1]), line(200, BIG_BODY, URLS[2]),
                   f"ERR - - {URLS[3]}", f"ERR - - {URLS[4]}", line(200, BIN_BODY, URLS[5]), line(201, b"", URLS[6]),
                   line(200, b"query ok", URLS[7]), line(503, b"down", URLS[8]), "ok: 5, failed: 4"]) + "\n"

task(
    id="029-batch-fetch", title="Fetch a list of URLs", group="agent", difficulty="medium",
    tags=["agent", "http", "timeouts", "hashing", "concurrency"],
    drics_allow="Io,Env,File:$DIR,Net:127.0.0.1:$FPORT,Net:127.0.0.1:$DEADPORT",
    timeout_s=40,
    description="""
Usage: `PROG URLS_FILE`

Fetch every URL listed in URLS_FILE (one per line; skip empty lines) and report on each one, in the
order of the file. Send one `GET` to each URL (exactly once; you may send them in parallel), follow no
redirects, and wait at most 2 seconds for each answer. Print one line per URL:

    STATUS SIZE SHA URL

the status, the size of the body in bytes, and the first 12 hex digits (lowercase) of the SHA-256 of
the body's bytes; or `ERR - - URL` when no answer came (a refused connection, or nothing within 2
seconds). Then print `ok: N, failed: M`, where N counts the statuses from 200 to 299 and M every other
line. Exit with status 0. If URLS_FILE cannot be read, exit with status 1.
""",
    example="""
    $ PROG urls.txt
    200 5 8ed3f6ad685b http://127.0.0.1:8123/a
    404 7 ffa63583dfa6 http://127.0.0.1:8123/b
    ERR - - http://127.0.0.1:9/x
    ok: 1, failed: 2
""",
    cases=[
        case("mixed", ["urls.txt"], {"stdout": OUT29, "server": {"requests": [
            {"method": "GET", "path": p} for p in ("/a", "/b", "/big", "/slow", "/bin", "/created", "/q", "/err")],
            "any_order": True}},
            files={"urls.txt": "\n".join(URLS[:4]) + "\n\n" + "\n".join(URLS[4:]) + "\n"}, fixture=BATCH_FX),
        case("one url", ["urls.txt"], {"stdout": line(200, b"alpha", "$URL/a") + "\nok: 1, failed: 0\n"},
             files={"urls.txt": "$URL/a"}, fixture=BATCH_FX),
        case("empty list", ["urls.txt"], {"stdout": "ok: 0, failed: 0\n"}, files={"urls.txt": "\n"}, fixture=BATCH_FX),
        case("missing list", ["nope.txt"], {"exit": 1}, fixture=BATCH_FX),
    ],
)
assert sha(b"alpha")[:12] == "8ed3f6ad685b" and sha(b"missing")[:12] == "ffa63583dfa6", (sha(b"alpha"), sha(b"missing"))

# ---- 030 download and verify --------------------------------------------------------------------

FILE30 = gen_bytes(300_000, 30)


def dl_fixture(data_b64=None, sum_text=None, sum_status=200, data_status=200, name="data.bin", gen=None):
    routes = [{"method": "GET", "path": f"/files/{name}.sha256", "status": sum_status, "body": sum_text or ""}]
    r = {"method": "GET", "path": f"/files/{name}", "status": data_status}
    if gen:
        r["body_gen"] = gen
    else:
        r["body_b64"] = data_b64 or ""
    routes.append(r)
    return {"name": "routes", "routes": routes}


GEN30 = {"size": 300_000, "seed": 30}
H30 = sha(FILE30)

task(
    id="030-download-verify", title="Download a file and verify its checksum", group="agent", difficulty="medium",
    tags=["agent", "http", "hashing", "files", "bytes"],
    drics_allow=NET_FILES,
    description="""
Usage: `PROG BASE_URL NAME OUTDIR`

Download a file, and keep it only if its checksum is right.

1. `GET BASE_URL/files/NAME.sha256`: a text body whose first 64 characters are the hex SHA-256 of the
   file (in either case), maybe followed by spaces, a name and a line end.
2. `GET BASE_URL/files/NAME`: the file's bytes (any bytes, not only text).

If both answer 200 and the SHA-256 of the bytes is the one given, create OUTDIR if it is missing (with
its parents), write the bytes to `OUTDIR/NAME`, print `saved OUTDIR/NAME (N bytes)` (OUTDIR as given,
then `/` and NAME) and exit with status 0. If a request does not answer 200, or gets no answer, print
`download failed` and the status on standard error and exit with status 1. If the checksum is not 64
hex digits, or does not match, print `checksum mismatch` on standard error and exit with status 1. In
both cases do not create `OUTDIR/NAME`, not even partly.
""",
    example=f"""
    $ PROG http://127.0.0.1:8123 data.bin out/nested
    saved out/nested/data.bin (300000 bytes)
""",
    cases=[
        case("good", ["$URL", "data.bin", "out/nested"],
             {"stdout": "saved out/nested/data.bin (300000 bytes)\n",
              "files_b64": {"out/nested/data.bin": base64.b64encode(FILE30).decode()},
              "server": {"requests": [{"method": "GET", "path": "/files/data.bin.sha256"}, {"method": "GET", "path": "/files/data.bin"}],
                         "any_order": True}},
             fixture=dl_fixture(sum_text=f"{H30}  data.bin\n", gen=GEN30)),
        case("uppercase sum, existing dir", ["$URL", "data.bin", "out"],
             {"stdout": "saved out/data.bin (300000 bytes)\n", "files_b64": {"out/data.bin": base64.b64encode(FILE30).decode()}},
             fixture=dl_fixture(sum_text=H30.upper(), gen=GEN30), dirs=["out"]),
        case("mismatch", ["$URL", "data.bin", "out"], {"exit": 1, "stdout": "", "stderr_contains": ["checksum mismatch"],
                                                       "absent": ["out/data.bin"]},
             fixture=dl_fixture(sum_text=sha(b"other") + "  data.bin\n", gen=GEN30)),
        case("malformed sum", ["$URL", "data.bin", "out"], {"exit": 1, "stdout": "", "stderr_contains": ["checksum mismatch"],
                                                            "absent": ["out/data.bin"]},
             fixture=dl_fixture(sum_text="abc123  data.bin\n", gen=GEN30)),
        case("no checksum", ["$URL", "data.bin", "out"], {"exit": 1, "stdout": "", "stderr_contains": ["download failed", "404"],
                                                          "absent": ["out/data.bin"]},
             fixture=dl_fixture(sum_text="nope", sum_status=404, gen=GEN30)),
        case("no file", ["$URL", "data.bin", "out"], {"exit": 1, "stdout": "", "stderr_contains": ["download failed", "500"],
                                                      "absent": ["out/data.bin"]},
             fixture=dl_fixture(sum_text=H30, data_status=500, gen=GEN30)),
        case("small text file", ["$URL", "notes.txt", "dl"],
             {"stdout": "saved dl/notes.txt (6 bytes)\n", "files": {"dl/notes.txt": "hello\n"}},
             fixture=dl_fixture(data_b64=base64.b64encode(b"hello\n").decode(), sum_text=sha(b"hello\n") + "\n", name="notes.txt")),
    ],
)
