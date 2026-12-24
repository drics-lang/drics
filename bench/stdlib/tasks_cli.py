"""The CLI group of the stdlib tier: tasks 001-014 (statements and hidden cases)."""
import datetime
import hashlib
import json
import random
import re

from fixtures import gen_bytes

FILE_GRANT = "Io,Env,File:$DIR"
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


# ---- 001 grep -----------------------------------------------------------------------------------

A_LOG = "INFO start\nERROR disk full\nwarn: error rate high\nINFO done\n"
B_LOG = "error: retry\nok\n"
C_TXT = "x\n\nx y"
BIG_LOG = "".join(f"line {i} status={'FAIL' if i % 1000 == 999 else 'ok'}\n" for i in range(20000))
G = {"a.log": A_LOG, "b.log": B_LOG, "c.txt": C_TXT,
     "u.txt": "Größe ERROR ünïcode\nnothing here\n"}

task(
    id="001-grep", title="grep for fixed strings", group="cli", difficulty="medium",
    tags=["cli", "files", "text", "exit-codes"],
    drics_allow=FILE_GRANT,
    description="""
A small `grep` that searches files for a fixed string.

Usage: `PROG [OPTION]... PATTERN FILE...`

Options come before PATTERN, each as its own argument:
- `-i`: ignore case (the tests use ASCII letters for case differences);
- `-n`: put the line number (from 1) and `:` before each printed line;
- `-v`: select the lines that do not contain PATTERN;
- `-c`: print only the number of selected lines of each file (`-n` is then ignored).
Any other argument that starts with `-` before PATTERN is a usage error. PATTERN is plain text, not a
regular expression; the empty pattern is in every line. At least one FILE must follow PATTERN.

Each file is UTF-8 text, split into lines at `\\n` (a `\\n` at the very end does not start another
line). Print the selected lines, in order, file by file. When more than one FILE is given, put the file
name as given and `:` before each printed line (before the line number). With `-c`, print one line per
file instead: `COUNT`, or `FILE:COUNT` when more than one FILE is given.

A file that cannot be read: print `grep: FILE: cannot read` on standard error, print nothing for it, and
go on with the next file.

Exit status: 2 after a usage error (with a message on standard error and nothing on standard output) or
when a file could not be read; otherwise 0 if at least one line was selected, else 1.
""",
    example="""
Files: `a.log` holds the four lines `INFO start`, `ERROR disk full`, `warn: error rate high`, `INFO done`,
and `b.log` holds `error: retry` and `ok`.

    $ PROG -i -n error a.log b.log
    a.log:2:ERROR disk full
    a.log:3:warn: error rate high
    b.log:1:error: retry
    (exit status 0)
""",
    cases=[
        case("plain", ["ERROR", "a.log"], {"stdout": "ERROR disk full\n"}, files=G),
        case("ignore case, numbers, two files", ["-i", "-n", "error", "a.log", "b.log"],
             {"stdout": "a.log:2:ERROR disk full\na.log:3:warn: error rate high\nb.log:1:error: retry\n"}, files=G),
        case("invert", ["-v", "INFO", "a.log"], {"stdout": "ERROR disk full\nwarn: error rate high\n"}, files=G),
        case("count, two files", ["-c", "-i", "error", "a.log", "b.log"], {"stdout": "a.log:2\nb.log:1\n"}, files=G),
        case("count, no match", ["-c", "-n", "nomatch", "a.log"], {"stdout": "0\n", "exit": 1}, files=G),
        case("no match", ["xyz", "a.log"], {"stdout": "", "exit": 1}, files=G),
        case("missing file", ["-n", "ok", "b.log", "missing.log"],
             {"stdout": "b.log:2:ok\n", "exit": 2, "stderr_contains": ["missing.log"]}, files=G),
        case("only a missing file", ["ok", "missing.log"], {"stdout": "", "exit": 2}, files=G),
        case("bad option", ["-x", "a", "a.log"], {"stdout": "", "exit": 2}, files=G),
        case("no file", ["ERROR"], {"stdout": "", "exit": 2}, files=G),
        case("empty pattern", ["-n", "", "b.log"], {"stdout": "1:error: retry\n2:ok\n"}, files=G),
        case("no final newline, empty line", ["-n", "x", "c.txt"], {"stdout": "1:x\n3:x y\n"}, files=G),
        case("invert keeps the empty line", ["-v", "-n", "x", "c.txt"], {"stdout": "2:\n"}, files=G),
        case("utf-8 text", ["-i", "error", "u.txt"], {"stdout": "Größe ERROR ünïcode\n"}, files=G),
        case("large file", ["-c", "FAIL", "big.log"], {"stdout": "20\n"}, files={"big.log": BIG_LOG}),
        case("large file, lines", ["-n", "status=FAIL", "big.log"],
             {"stdout": "".join(f"{i + 1}:line {i} status=FAIL\n" for i in range(999, 20000, 1000))},
             files={"big.log": BIG_LOG}),
    ],
)

# ---- 002 config merge ---------------------------------------------------------------------------

DEFAULTS = {"server": {"host": "0.0.0.0", "port": 80, "tls": {"enabled": False}},
            "log": {"level": "info", "targets": ["stdout"]}, "features": {"beta": False}, "name": "app"}
CONFIG = {"server": {"port": 8080, "tls": {"cert": "/etc/c.pem"}}, "log": {"targets": ["file"]},
          "features": None, "greeting": "héllo ☃"}
CF = {"defaults.json": json.dumps(DEFAULTS, indent=2), "config.json": json.dumps(CONFIG, ensure_ascii=False)}
MERGED = {"server": {"host": "0.0.0.0", "port": 8080, "tls": {"enabled": False, "cert": "/etc/c.pem"}},
          "log": {"level": "info", "targets": ["file"]}, "features": None, "name": "app", "greeting": "héllo ☃"}


def merged(**changes):
    m = json.loads(json.dumps(MERGED))
    for path, v in changes.items():
        keys = path.split("__")
        d = m
        for k in keys[:-1]:
            if not isinstance(d.get(k), dict):
                d[k] = {}
            d = d[k]
        d[keys[-1]] = v
    return m


task(
    id="002-config-merge", title="Merge configuration layers", group="cli", difficulty="medium",
    tags=["cli", "json", "env", "files"],
    drics_allow=FILE_GRANT,
    description="""
Merge a program's configuration from four sources, each later one winning over the ones before:
1. the JSON file DEFAULTS,
2. the JSON file CONFIG,
3. the environment variables whose names start with `APP_`,
4. the `--set KEY=VALUE` arguments, in the order given.

Usage: `PROG DEFAULTS CONFIG [--set KEY=VALUE]...`

Both files hold a JSON object. Merging an object into an object merges them key by key, recursively;
any other value replaces what was there (an array replaces an array and is not appended to; `null` is a
value like any other and replaces too).

An environment variable such as `APP_DB__HOST=x` sets the key path `db.host`: take the name after
`APP_`, make it lowercase, and split it at each `__` (two underscores). Apply the variables in the byte
order of their names. A `--set` KEY is a key path with `.` between the keys (`db.port`); the VALUE is
everything after the first `=`. Setting a path creates the objects along it that are missing, and
replaces a value along it that is not an object with a new object.

A VALUE, from the environment or from `--set`, is parsed as JSON if it is valid JSON (`8080`, `true`,
`null`, `"x"`, `[1, 2]`, `{"a": 1}`), and is otherwise the string itself (`localhost`, or the empty
string).

Print the merged object as JSON on standard output (it is compared as JSON, so spacing and key order do
not matter). Errors: a file that cannot be read, is not valid JSON or does not hold an object, a
`--set` argument without `=`, or a wrong number of arguments: print a message on standard error that
names the file or the argument, and exit with status 1.
""",
    example="""
`defaults.json` is {"server": {"host": "0.0.0.0", "port": 80}, "debug": false} and `config.json` is
{"server": {"port": 8080}}.

    $ APP_SERVER__HOST=127.0.0.1 PROG defaults.json config.json --set debug=true --set server.name=web
    {"server": {"host": "127.0.0.1", "port": 8080, "name": "web"}, "debug": true}
""",
    cases=[
        case("files only", ["defaults.json", "config.json"], {"stdout_json": MERGED}, files=CF),
        case("environment", ["defaults.json", "config.json"],
             {"stdout_json": merged(server__host="127.0.0.1", log__level="debug", features__beta=True,
                                    name=42, empty="")},
             files=CF, env={"APP_SERVER__HOST": "127.0.0.1", "APP_LOG__LEVEL": '"debug"',
                            "APP_FEATURES__BETA": "true", "APP_NAME": "42", "APP_EMPTY": "", "OTHER": "1",
                            "XAPP_NAME": "no"}),
        case("set arguments", ["defaults.json", "config.json", "--set", "server.port=9000", "--set",
                               'log.targets=["a", "b"]', "--set", "name=my app", "--set", "k=a=b"],
             {"stdout_json": merged(server__port=9000, log__targets=["a", "b"], name="my app", k="a=b")},
             files=CF),
        case("set wins over env", ["defaults.json", "config.json", "--set", "server.port=2", "--set",
                                   "server.tls.enabled=true"],
             {"stdout_json": merged(server__port=2, server__tls__enabled=True, server__host="h")},
             files=CF, env={"APP_SERVER__PORT": "1", "APP_SERVER__HOST": "h"}),
        case("env applied in name order", ["defaults.json", "config.json"],
             {"stdout_json": merged(a={"b": 2})}, files=CF, env={"APP_A__B": "2", "APP_A": "1"}),
        case("set replaces a scalar on the path", ["defaults.json", "config.json", "--set", "name.first=x",
                                                   "--set", 'deep.a.b={"x": [1, {"y": null}]}'],
             {"stdout_json": merged(name={"first": "x"}, deep={"a": {"b": {"x": [1, {"y": None}]}}})}, files=CF),
        case("null replaces an object", ["defaults.json", "config.json", "--set", "server=null"],
             {"stdout_json": merged(server=None)}, files=CF),
        case("missing config", ["defaults.json", "nope.json"], {"exit": 1, "stderr_contains": ["nope.json"]},
             files=CF),
        case("bad json", ["defaults.json", "config.json"], {"exit": 1, "stderr_contains": ["defaults.json"]},
             files={"defaults.json": "{\"a\": 1,}", "config.json": "{}"}),
        case("not an object", ["defaults.json", "config.json"], {"exit": 1, "stderr_contains": ["config.json"]},
             files={"defaults.json": "{}", "config.json": "[1, 2]"}),
        case("set without =", ["defaults.json", "config.json", "--set", "noequals"],
             {"exit": 1, "stderr_contains": ["noequals"]}, files=CF),
    ],
)

# ---- 003 csv report -----------------------------------------------------------------------------

SALES1 = ('date,region,product,units,price\n'
          '2026-01-02,North,"Widget, large",3,25.00\n'
          '2026-01-02,South,Gadget,10,9.99\n'
          '2026-01-03,North,Gizmo,5,12.5\n'
          '2026-01-04,East,"Say ""hi"" mug",2,7\n'
          '2026-01-05,South,Widget,1,25.00\n'
          '2026-01-05,North,Gizmo,abc,1.00\n'
          '2026-01-06,East,Gadget,4,9.99,extra\n')
SALES2 = 'price,units,product,region,note\r\n1.50,2,Pen,West,\r\n\r\n3.00,1,Pad,West,x\r\n0.75,4,Pen,Alpha,"a, b"\r\n'
SALES3 = 'region,product,units,price\nB,x,1,1\nA,y,1,1\n"Q, 1",z,1,1\n'
SALES4 = ('region,product,units,price\nR,a,1,1.234\nR,b,1,1.\nR,c,1,.5\nR,d,-1,1\nR,e,1.0,1\nR,f,,1\n'
          'R,g,+3,1\nR,h,0,5\nR,i,2,0.05\n')


def csv_field(s):
    return '"' + s.replace('"', '""') + '"' if ("," in s or '"' in s) else s


def sales_big():
    rnd = random.Random(3)
    regions = ["North", "South", "East", "West", "Central, HQ", "Nord-Ost"]
    products = ["Widget", "Gadget", "Gizmo", 'Mug "XL"', "Pen, blue", "Pad"]
    rows = ["id,region,product,price,units"]
    for i in range(20000):
        r, p = rnd.choice(regions), rnd.choice(products)
        price = f"{rnd.randint(0, 999)}.{rnd.randint(0, 99):02d}" if rnd.random() < 0.8 else str(rnd.randint(1, 50))
        units = str(rnd.randint(0, 40))
        if i % 997 == 5:
            units = "x" + units
        rows.append(",".join([str(i), csv_field(r), csv_field(p), price, units]))
    text = "\n".join(rows) + "\n"
    agg = {}
    tu = tc = 0
    for line in rows[1:]:
        f = next(iter([[x for x in __import__("csv").reader([line])][0]]))
        _, region, product, price, units = f
        if not re.fullmatch(r"[0-9]{1,6}", units) or not re.fullmatch(r"[0-9]+(\.[0-9]{1,2})?", price):
            continue
        whole, _, frac = price.partition(".")
        cents = int(whole) * 100 + int((frac + "00")[:2])
        u = int(units)
        a = agg.setdefault(region, {"units": 0, "rev": 0, "prod": {}})
        a["units"] += u
        a["rev"] += u * cents
        a["prod"][product] = a["prod"].get(product, 0) + u * cents
        tu += u
        tc += u * cents
    out = ["region,units,revenue,top_product"]
    for region, a in sorted(agg.items(), key=lambda kv: (-kv[1]["rev"], kv[0].encode())):
        top = sorted(a["prod"].items(), key=lambda kv: (-kv[1], kv[0].encode()))[0][0]
        out.append(f"{csv_field(region)},{a['units']},{a['rev'] // 100}.{a['rev'] % 100:02d},{csv_field(top)}")
    out.append(f"TOTAL,{tu},{tc // 100}.{tc % 100:02d},")
    return text, "\n".join(out) + "\n"


BIG_SALES, BIG_REPORT = sales_big()

task(
    id="003-csv-report", title="CSV sales report", group="cli", difficulty="medium",
    tags=["cli", "csv", "decimal", "sorting"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG SALES_CSV`

Read a CSV file of sales and print a report per region.

The file is CSV as in RFC 4180: fields are separated by `,`; a field may be quoted with `"`, and inside
the quotes `""` stands for one `"` and `,` is part of the field. No field holds a line break. Lines end
with `\\n` or `\\r\\n`. The first line is the header: it names the columns, which include `region`,
`product`, `units` and `price`, in any order, and maybe others. Blank lines are ignored.

A row is bad if it does not have as many fields as the header, if `units` is not 1 to 6 digits `0-9`,
or if `price` is not one or more digits, optionally followed by `.` and one or two digits (`12`,
`12.5` and `12.50` are good; `1.234`, `1.`, `.5`, `-1` and `1e2` are bad). Print `line N: bad row` on
standard error for each bad row (N is its line number in the file, the header being line 1) and leave
it out.

For each region, add up the units and the revenue (units × price, computed exactly, in cents). Print a
CSV report on standard output:

    region,units,revenue,top_product
    <one row per region>
    TOTAL,<units>,<revenue>,

The regions are sorted by revenue, highest first, and by region name (byte order) when the revenue is
equal. `revenue` has exactly two decimals. `top_product` is the region's product with the highest
revenue (the first in byte order when several are equal). A field of the report is quoted, as in the
input, only when it contains `,` or `"` (with each `"` doubled). The `TOTAL` row adds up all good rows
and has an empty last field. Exit with status 0, even when some rows were bad; if the file cannot be
read or has no header line, exit with status 1.
""",
    example="""
`sales.csv`:

    date,region,product,units,price
    2026-01-02,North,"Widget, large",3,25.00
    2026-01-02,South,Gadget,10,9.99
    2026-01-03,North,Gizmo,5,12.5

    $ PROG sales.csv
    region,units,revenue,top_product
    North,8,137.50,"Widget, large"
    South,10,99.90,Gadget
    TOTAL,18,237.40,
""",
    cases=[
        case("mixed", ["sales.csv"], {"stdout": 'region,units,revenue,top_product\nNorth,8,137.50,"Widget, large"\n'
                                                'South,11,124.90,Gadget\nEast,2,14.00,"Say ""hi"" mug"\nTOTAL,21,276.40,\n',
                                      "stderr_contains": ["line 7", "line 8"]}, files={"sales.csv": SALES1}),
        case("crlf, column order, ties", ["s.csv"], {"stdout": "region,units,revenue,top_product\nWest,3,6.00,Pad\n"
                                                               "Alpha,4,3.00,Pen\nTOTAL,7,9.00,\n"},
             files={"s.csv": SALES2}),
        case("equal revenue sorts by name", ["s.csv"],
             {"stdout": 'region,units,revenue,top_product\nA,1,1.00,y\nB,1,1.00,x\n"Q, 1",1,1.00,z\nTOTAL,3,3.00,\n'},
             files={"s.csv": SALES3}),
        case("bad numbers", ["s.csv"], {"stdout": "region,units,revenue,top_product\nR,2,0.10,i\nTOTAL,2,0.10,\n",
                                        "stderr_contains": ["line 2", "line 5", "line 8"]},
             files={"s.csv": SALES4}),
        case("header only", ["s.csv"], {"stdout": "region,units,revenue,top_product\nTOTAL,0,0.00,\n"},
             files={"s.csv": "region,product,units,price\n"}),
        case("missing file", ["nope.csv"], {"exit": 1}),
        case("large file", ["big.csv"], {"stdout": BIG_REPORT}, files={"big.csv": BIG_SALES}),
    ],
)

# ---- 004 git log summary ------------------------------------------------------------------------

GITLOG = """commit 1111111111111111111111111111111111111111 (HEAD -> main)
Author: Ada Lovelace <ada@example.com>
Date:   2026-11-20T09:00:00+01:00

    Fix parser bug

    commit 9999999999999999999999999999999999999999 is mentioned here
    1\t1\tnot/a/file.txt

10\t2\tsrc/parser.rs
1\t1\tREADME.md

commit 2222222222222222222222222222222222222222
Merge: 1111111 3333333
Author: Grace Hopper <grace@example.com>
Date:   2026-11-19T23:30:00-05:00

    Merge branch 'feature'

commit 3333333333333333333333333333333333333333
Author: Ada Lovelace <ada@example.com>
Date:   2026-11-10T00:30:00+02:00

    Add lexer

20\t0\tsrc/lexer.rs
5\t3\tsrc/parser.rs
-\t-\tassets/logo.png

commit 4444444444444444444444444444444444444444
Author: Grace Hopper <grace@example.com>
Date:   2026-11-05T12:00:00Z

    Docs

3\t1\tREADME.md

commit 5555555555555555555555555555555555555555
Author: Ada Lovelace <ada.l@example.com>
Date:   2026-11-02T08:15:00+00:00

    Start

5\t0\tsrc/parser.rs
"""

GITLOG2 = """commit aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
Merge: 1 2
Author: Linus <l@k.org>
Date:   2026-07-01T23:59:59-07:00

    Merge
"""

GITLOG3 = """commit bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
Author: Zed <z@x.io>
Date:   2026-01-01T00:00:00+05:30

    Rename

0\t0\tdocs/{old => new}.md
2\t0\tdocs/my file.md

commit cccccccccccccccccccccccccccccccccccccccc
Author: Amy <a@x.io>
Date:   2025-12-31T18:00:00Z

    Two

1\t0\tdocs/my file.md
1\t1\tb.txt
1\t1\ta.txt
"""

task(
    id="004-git-summary", title="Summarize a git log", group="cli", difficulty="hard",
    tags=["cli", "parsing", "time", "sorting"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG LOG [--since YYYY-MM-DD]`

LOG is a file that holds the output of `git log --numstat --date=iso-strict` (no git is run). Each
commit starts with a line `commit <40 hex digits>`, sometimes followed by more text (` (HEAD -> main)`).
Then come header lines, `Key: value`: `Author: Name <email>`, `Date:` followed by spaces and an RFC 3339
timestamp with an offset, and maybe others (`Merge: ...`). Then a blank line and the message, each of
its lines indented by 4 spaces (blank message lines may be empty). Unless the commit changed no files, a
blank line and one line per changed file follow: `ADDED<TAB>DELETED<TAB>PATH`, where ADDED and DELETED
are numbers, or `-` for a binary file (count it as 0). A PATH is any text to the end of the line.

With `--since DATE`, use only the commits whose date, converted to UTC, falls on DATE or later (UTC).

Print:

    commits: 5
    authors: 2
    Ada Lovelace <ada@example.com>: 3 commits, +40 -7
    Grace Hopper <grace@example.com>: 2 commits, +3 -1
    top files: src/parser.rs (3), README.md (2), src/lexer.rs (1)
    range: 2026-11-02 .. 2026-11-20

An author is the whole `Name <email>` text. Authors are sorted by their number of commits, most first,
then by that text in byte order; the word is always `commits`, and `+A -D` are the lines added and
deleted in their commits. `top files` lists the (at most three) paths changed by the most commits, most
first, then by path in byte order; leave the line out when no file was changed. `range` gives the UTC
dates of the earliest and the latest commit. When no commit is left, print only `commits: 0`.
A LOG that cannot be read, or a bad `--since` date, is an error: exit with status 1.
""",
    example="""
`r.log`:

""" + "".join("    " + l + "\n" for l in GITLOG3.split("\n")) + """
    $ PROG r.log
    commits: 2
    authors: 2
    Amy <a@x.io>: 1 commits, +3 -2
    Zed <z@x.io>: 1 commits, +2 -0
    top files: docs/my file.md (2), a.txt (1), b.txt (1)
    range: 2025-12-31 .. 2025-12-31

With `--since 2026-11-10`, a commit dated `2026-11-10T00:30:00+02:00` (2026-11-09 in UTC) is left out.
""",
    cases=[
        case("whole log", ["git.log"], {"stdout": """commits: 5
authors: 3
Ada Lovelace <ada@example.com>: 2 commits, +36 -6
Grace Hopper <grace@example.com>: 2 commits, +3 -1
Ada Lovelace <ada.l@example.com>: 1 commits, +5 -0
top files: src/parser.rs (3), README.md (2), assets/logo.png (1)
range: 2026-11-02 .. 2026-11-20
"""}, files={"git.log": GITLOG}),
        case("since, in UTC", ["git.log", "--since", "2026-11-10"], {"stdout": """commits: 2
authors: 2
Ada Lovelace <ada@example.com>: 1 commits, +11 -3
Grace Hopper <grace@example.com>: 1 commits, +0 -0
top files: README.md (1), src/parser.rs (1)
range: 2026-11-20 .. 2026-11-20
"""}, files={"git.log": GITLOG}),
        case("since, nothing left", ["git.log", "--since", "2026-12-01"], {"stdout": "commits: 0\n"},
             files={"git.log": GITLOG}),
        case("bad since", ["git.log", "--since", "2026-13-01"], {"exit": 1}, files={"git.log": GITLOG}),
        case("missing log", ["none.log"], {"exit": 1}),
        case("merge only", ["m.log"], {"stdout": "commits: 1\nauthors: 1\nLinus <l@k.org>: 1 commits, +0 -0\n"
                                                  "range: 2026-07-02 .. 2026-07-02\n"}, files={"m.log": GITLOG2}),
        case("paths with spaces and braces", ["r.log"], {"stdout": """commits: 2
authors: 2
Amy <a@x.io>: 1 commits, +3 -2
Zed <z@x.io>: 1 commits, +2 -0
top files: docs/my file.md (2), a.txt (1), b.txt (1)
range: 2025-12-31 .. 2025-12-31
"""}, files={"r.log": GITLOG3}),
    ],
)

# ---- 005 argument parsing (std.cli) -------------------------------------------------------------


def opts(dest, keep=None, label=None, dry_run=False, verbose=False, sources=()):
    return {"dest": dest, "keep": keep, "label": label, "dry_run": dry_run, "verbose": verbose,
            "sources": list(sources)}


task(
    id="005-cli-args", title="Parse command-line flags", group="cli", difficulty="easy",
    tags=["cli", "args", "json"],
    drics_allow="Io,Env",
    description="""
Usage: `PROG [FLAGS] DEST [SOURCE]...`

This is the argument parser of a backup tool: it only parses its arguments and prints what they say.

Flags may come anywhere among the other arguments (before, between or after them):
- `--keep N` or `--keep=N`: how many backups to keep, an integer (`3`, `-1`);
- `--label TEXT` or `--label=TEXT`: a label (any text, even empty);
- `--dry-run`: a switch;
- `--verbose`: a switch.
Each flag is given at most once. Every other argument is positional: the first is DEST and the rest
are the SOURCEs, in order (there may be none).

Print one JSON object on standard output (compared as JSON):

    {"dest": "/backups", "keep": 3, "label": null, "dry_run": false, "verbose": true, "sources": ["docs", "src"]}

`keep` and `label` are `null` when not given. Errors: exit with status 2, with a message on standard
error and nothing on standard output, when an argument starts with `--` but is not one of the four
flags (the message must contain the argument up to any `=`, as `--colour`), when the value of `--keep`
is not an integer (the message must contain `keep`), when `--keep` or `--label` is the last argument
and has no value, or when there is no DEST (the message must contain `dest`).
""",
    example="""
    $ PROG /b docs --dry-run --label "nightly run" src --keep 10
    {"dest": "/b", "keep": 10, "label": "nightly run", "dry_run": true, "verbose": false, "sources": ["docs", "src"]}
""",
    cases=[
        case("equals form", ["--keep=3", "/backups", "docs", "src"], {"stdout_json": opts("/backups", 3, sources=["docs", "src"])}),
        case("flags between", ["/b", "a", "--dry-run", "--label", "nightly run", "b", "--verbose", "--keep", "10"],
             {"stdout_json": opts("/b", 10, "nightly run", True, True, ["a", "b"])}),
        case("dest only", ["/b"], {"stdout_json": opts("/b")}),
        case("label with =", ["--label=x=y", "/b"], {"stdout_json": opts("/b", label="x=y")}),
        case("empty label", ["--label=", "/b", "s"], {"stdout_json": opts("/b", label="", sources=["s"])}),
        case("negative keep", ["--keep=-1", "/b"], {"stdout_json": opts("/b", keep=-1)}),
        case("unknown flag", ["--colour", "/b"], {"exit": 2, "stdout": "", "stderr_contains": ["--colour"]}),
        case("unknown flag with value", ["/b", "--retain=5"], {"exit": 2, "stdout": "", "stderr_contains": ["--retain"]}),
        case("bad keep", ["--keep=three", "/b"], {"exit": 2, "stdout": "", "stderr_contains": ["keep"]}),
        case("no dest", ["--verbose"], {"exit": 2, "stdout": "", "stderr_contains": ["dest"]}),
        case("missing value", ["/b", "--keep"], {"exit": 2, "stdout": ""}),
    ],
)

# ---- 006 path walk ------------------------------------------------------------------------------

TREE = {"proj/README.md": "# Project\n", "proj/a-b.txt": "ab\n", "proj/a/x.txt": "xyz",
        "proj/a/deep/notes.md": "hello world\n", "proj/.git/config": "secret", "proj/a/.hidden.md": "h",
        "proj/docs/guide.MD": "G", "proj/docs/empty.md": "", "proj/ü.txt": "u"}
TREE_LINKS = {"proj/link-to-a": "a", "proj/a/file-link.md": "deep/notes.md"}
ALL = ("README.md\t10\na-b.txt\t3\na/deep/notes.md\t12\na/x.txt\t3\ndocs/empty.md\t0\ndocs/guide.MD\t1\n"
       "ü.txt\t1\ntotal: 7 files, 30 bytes\n")


def big_tree():
    rnd = random.Random(6)
    files, lines = {}, []
    for i in range(400):
        depth = rnd.randint(0, 3)
        parts = [rnd.choice(["src", "lib", "a", "a-b", "docs", "Z", "x.y"]) for _ in range(depth)]
        name = f"f{i:03d}" + rnd.choice([".md", ".txt", ".rs", ""])
        rel = "/".join(parts + [name])
        if any(rel == r or rel.startswith(r + "/") or r.startswith(rel + "/") for r in files):
            continue
        content = "x" * rnd.randint(0, 50)
        files[rel] = content
    total = 0
    for rel in sorted(files, key=lambda r: r.encode()):
        if rel.endswith(".md"):
            lines.append(f"{rel}\t{len(files[rel])}")
            total += len(files[rel])
    return {"big/" + r: c for r, c in files.items()}, "\n".join(lines + [f"total: {len(lines)} files, {total} bytes"]) + "\n"


BIG_TREE, BIG_TREE_MD = big_tree()

task(
    id="006-path-walk", title="List a directory tree", group="cli", difficulty="medium",
    tags=["cli", "files", "paths", "sorting"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG ROOT [--ext EXT]`

List every regular file under the directory ROOT, at any depth. Skip every file and directory whose
name starts with `.`, and everything inside such a directory. Symbolic links are neither listed nor
followed. With `--ext EXT` (such as `.md`), list only the files whose name ends with EXT, compared
case-sensitively.

Print one line per file, `PATH<TAB>SIZE`: PATH relative to ROOT, with `/` between its parts, and SIZE
the file's size in bytes. Sort the lines by PATH in byte order of its UTF-8 text (so `a-b.txt` comes
before `a/x.txt`, because `-` is before `/`). Then print `total: N files, M bytes`.
ROOT may end with `/`. If ROOT is not a directory that can be read, exit with status 1.
""",
    example="""
With `proj/README.md` (10 bytes), `proj/a-b.txt` (3 bytes), `proj/a/x.txt` (3 bytes) and `proj/.git/config`:

    $ PROG proj
    README.md	10
    a-b.txt	3
    a/x.txt	3
    total: 3 files, 16 bytes
""",
    cases=[
        case("everything", ["proj"], {"stdout": ALL}, files=TREE, symlinks=TREE_LINKS, dirs=["proj/b"]),
        case("extension", ["proj", "--ext", ".md"],
             {"stdout": "README.md\t10\na/deep/notes.md\t12\ndocs/empty.md\t0\ntotal: 3 files, 22 bytes\n"},
             files=TREE, symlinks=TREE_LINKS),
        case("trailing slash", ["proj/"], {"stdout": ALL}, files=TREE, symlinks=TREE_LINKS),
        case("subdirectory", ["proj/a"], {"stdout": "deep/notes.md\t12\nx.txt\t3\ntotal: 2 files, 15 bytes\n"},
             files=TREE, symlinks=TREE_LINKS),
        case("empty directory", ["empty"], {"stdout": "total: 0 files, 0 bytes\n"}, dirs=["empty"]),
        case("missing root", ["nope"], {"exit": 1}),
        case("many files", ["big", "--ext", ".md"], {"stdout": BIG_TREE_MD}, files=BIG_TREE),
    ],
)

# ---- 007 regex extract --------------------------------------------------------------------------

MAIL = """From: Alice <Alice@Example.com>
To: bob@mail.example.co.uk.
Cc: first.last+tag@sub.domain.org, x@y.z, a@b@c.com
Order ORD-2026-000123 paid $19.99 (ORD-2026-000123 again)
Refund for XORD-2026-000999 and ORD-2026-0001234 is $5
New order: ORD-2025-000042, total $100.00, tip $3.5
"""
EMAIL_RE = r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}"
ORDER_RE = r"\bORD-[0-9]{4}-[0-9]{6}\b"
AMOUNT_RE = r"\$[0-9]+(\.[0-9]{2})?"


def extract(text):
    emails = sorted({m.lower() for m in re.findall(EMAIL_RE, text)})
    orders = []
    for m in re.finditer(ORDER_RE, text, re.ASCII):
        if m.group(0) not in orders:
            orders.append(m.group(0))
    cents = 0
    for m in re.finditer(AMOUNT_RE, text):
        s = m.group(0)[1:]
        whole, _, frac = s.partition(".")
        cents += int(whole) * 100 + (int(frac) if frac else 0)
    out = [f"emails: {len(emails)}"] + emails + [f"orders: {len(orders)}"] + orders
    out.append(f"total: ${cents // 100}.{cents % 100:02d}")
    return "\n".join(out) + "\n"


def big_mail():
    rnd = random.Random(7)
    words = ["hello", "ORD-2026-", "pay", "$", "@", "x.y", "mail", "-", ".", "co", "_", "%", "+", "ORD", "\n"]
    parts = []
    for i in range(30000):
        k = rnd.random()
        if k < 0.05:
            parts.append(f"user{rnd.randint(1, 300)}.{rnd.choice(['A', 'b'])}@host{rnd.randint(1, 9)}.{rnd.choice(['com', 'IO', 'c', 'org.uk'])}")
        elif k < 0.08:
            parts.append(f"ORD-{rnd.randint(2020, 2030)}-{rnd.randint(0, 999999):06d}{rnd.choice(['', '', '7', 'x'])}")
        elif k < 0.12:
            parts.append(f"${rnd.randint(0, 9999)}{rnd.choice(['', '.5', '.25', '.99', ','])}")
        else:
            parts.append(rnd.choice(words) + rnd.choice(["", " ", "  "]))
    text = " ".join(parts)
    return text, extract(text)


BIG_MAIL, BIG_MAIL_OUT = big_mail()
assert extract(MAIL) == ("emails: 4\nalice@example.com\nb@c.com\nbob@mail.example.co.uk\nfirst.last+tag@sub.domain.org\n"
                         "orders: 2\nORD-2026-000123\nORD-2025-000042\ntotal: $127.99\n")

task(
    id="007-regex-extract", title="Extract emails, order ids and amounts", group="cli", difficulty="medium",
    tags=["cli", "regex", "text"],
    drics_allow=FILE_GRANT,
    description=f"""
Usage: `PROG FILE`

Find three kinds of items in a text file, given here as regular expressions (RE2 / Perl syntax, ASCII
classes; `\\b` is a word boundary, between a character of `[A-Za-z0-9_]` and one that is not, or the
start or end of the text):

- emails: `{EMAIL_RE}`
- order ids: `{ORDER_RE}`
- amounts: `{AMOUNT_RE}`

Each pattern is applied to the whole text on its own, as `findall` does: the leftmost match, as long as
the pattern makes it (greedy, with backtracking), then the next match after it, with no overlap.

Print:

    emails: N
    <each email, lowercased, without duplicates, sorted in byte order, one per line>
    orders: N
    <each order id, without duplicates, in the order of its first appearance>
    total: $D.CC

`total` is the sum of every amount found (duplicates included), exactly, with two decimals: `$5` is
5.00 and `$19.99` is 19.99. If the file cannot be read, exit with status 1.
""",
    example="""
For a file holding `Mail Bob@Example.com about ORD-2026-000123: $19.99 and $5`:

    $ PROG notes.txt
    emails: 1
    bob@example.com
    orders: 1
    ORD-2026-000123
    total: $24.99
""",
    cases=[
        case("mail", ["mail.txt"], {"stdout": extract(MAIL)}, files={"mail.txt": MAIL}),
        case("empty", ["e.txt"], {"stdout": "emails: 0\norders: 0\ntotal: $0.00\n"}, files={"e.txt": ""}),
        case("large amounts", ["m.txt"], {"stdout": "emails: 0\norders: 0\ntotal: $12345678901235.00\n"},
             files={"m.txt": "pay $12345678901234.56 and $0.44 now"}),
        case("missing file", ["nope.txt"], {"exit": 1}),
        case("large text", ["big.txt"], {"stdout": BIG_MAIL_OUT}, files={"big.txt": BIG_MAIL}),
    ],
)

# ---- 008 time zone report -----------------------------------------------------------------------

MEET1 = {"zones": ["Europe/Berlin", "America/New_York", "Asia/Kolkata", "Australia/Lord_Howe"],
         "meetings": [{"title": "Standup", "start": "2026-03-29T00:30:00Z", "minutes": 90},
                      {"title": "Late call", "start": "2026-11-01T01:30:00-04:00", "minutes": 60},
                      {"title": "Overnight", "start": "2026-06-15T22:00:00Z", "minutes": 1500}]}
OUT1 = """Standup
  Europe/Berlin: 2026-03-29 01:30-04:00 (UTC+01:00)
  America/New_York: 2026-03-28 20:30-22:00 (UTC-04:00)
  Asia/Kolkata: 2026-03-29 06:00-07:30 (UTC+05:30)
  Australia/Lord_Howe: 2026-03-29 11:30-13:00 (UTC+11:00)
Late call
  Europe/Berlin: 2026-11-01 06:30-07:30 (UTC+01:00)
  America/New_York: 2026-11-01 01:30-01:30 (UTC-04:00)
  Asia/Kolkata: 2026-11-01 11:00-12:00 (UTC+05:30)
  Australia/Lord_Howe: 2026-11-01 16:30-17:30 (UTC+11:00)
Overnight
  Europe/Berlin: 2026-06-16 00:00-01:00 +1d (UTC+02:00)
  America/New_York: 2026-06-15 18:00-19:00 +1d (UTC-04:00)
  Asia/Kolkata: 2026-06-16 03:30-04:30 +1d (UTC+05:30)
  Australia/Lord_Howe: 2026-06-16 08:30-09:30 +1d (UTC+10:30)
"""
MEET2 = {"zones": ["UTC", "America/St_Johns", "Pacific/Chatham", "Asia/Tokyo"],
         "meetings": [{"title": "Review", "start": "2026-12-31T23:00:00+00:00", "minutes": 120},
                      {"title": "Long", "start": "2026-01-10T23:45:30.5Z", "minutes": 2910}]}
OUT2 = """Review
  UTC: 2026-12-31 23:00-01:00 +1d (UTC+00:00)
  America/St_Johns: 2026-12-31 19:30-21:30 (UTC-03:30)
  Pacific/Chatham: 2027-01-01 12:45-14:45 (UTC+13:45)
  Asia/Tokyo: 2027-01-01 08:00-10:00 (UTC+09:00)
Long
  UTC: 2026-01-10 23:45-00:15 +3d (UTC+00:00)
  America/St_Johns: 2026-01-10 20:15-20:45 +2d (UTC-03:30)
  Pacific/Chatham: 2026-01-11 13:30-14:00 +2d (UTC+13:45)
  Asia/Tokyo: 2026-01-11 08:45-09:15 +2d (UTC+09:00)
"""


def tz_oracle(doc):
    from zoneinfo import ZoneInfo
    out = []
    for m in doc["meetings"]:
        out.append(m["title"])
        s = datetime.datetime.fromisoformat(m["start"].replace("Z", "+00:00"))
        e = s + datetime.timedelta(minutes=m["minutes"])
        for z in doc["zones"]:
            ls, le = s.astimezone(ZoneInfo(z)), e.astimezone(ZoneInfo(z))
            off = ls.utcoffset()
            mins = int(off.total_seconds() // 60)
            sign = "+" if mins >= 0 else "-"
            mins = abs(mins)
            days = (le.date() - ls.date()).days
            extra = f" +{days}d" if days else ""
            out.append(f"  {z}: {ls:%Y-%m-%d %H:%M}-{le:%H:%M}{extra} (UTC{sign}{mins // 60:02d}:{mins % 60:02d})")
    return "\n".join(out) + "\n"


assert tz_oracle(MEET1) == OUT1, tz_oracle(MEET1)
assert tz_oracle(MEET2) == OUT2, tz_oracle(MEET2)


def tz_big():
    rnd = random.Random(8)
    zones = ["Europe/London", "America/Los_Angeles", "Asia/Kathmandu", "Australia/Adelaide", "America/Sao_Paulo",
             "Europe/Lisbon", "Asia/Tehran", "America/Halifax", "Europe/Dublin", "Pacific/Apia"]
    ms = []
    for i in range(60):
        t = datetime.datetime(2026, 1, 1, tzinfo=datetime.timezone.utc) + datetime.timedelta(minutes=rnd.randint(0, 525600 - 1))
        off = rnd.choice([0, 60, -300, 330, -210, 765])
        lt = t.astimezone(datetime.timezone(datetime.timedelta(minutes=off)))
        ms.append({"title": f"M{i}", "start": lt.isoformat().replace("+00:00", "Z"), "minutes": rnd.randint(1, 3000)})
    doc = {"zones": zones, "meetings": ms}
    return doc


TZ_BIG = tz_big()

task(
    id="008-tz-report", title="Meeting times across time zones", group="cli", difficulty="hard",
    tags=["cli", "time", "time-zones", "json"],
    drics_allow=FILE_GRANT,
    notes={"all": "The system's IANA time zone database is installed in /usr/share/zoneinfo (TZif files)."},
    description="""
Usage: `PROG MEETINGS_JSON`

The file holds {"zones": [ZONE, ...], "meetings": [{"title": TEXT, "start": TIMESTAMP, "minutes": N},
...]}. ZONE is an IANA time zone name (`Europe/Berlin`, `UTC`). TIMESTAMP is an RFC 3339 timestamp with
any offset (`2026-03-29T00:30:00Z`, `2026-11-01T01:30:00-04:00`, maybe with a fraction of a second);
N is a positive number of minutes.

For each meeting, in order, print its title, then one line per zone, in the order given:

    `  ZONE: YYYY-MM-DD HH:MM-HH:MM (UTC+HH:MM)`

the local date and time when the meeting starts, the local time when it ends (the start plus N
minutes), and the zone's offset from UTC at the start (`UTC+01:00`, `UTC-03:30`, `UTC+00:00`). Seconds
are dropped, not rounded. When the meeting ends on a later local date than it starts, add ` +Kd` after
the end time, K being the number of days between the two local dates (`23:30-00:30 +1d`). Local times
follow the zone's daylight-saving rules: a meeting may start before a change and end after it.

If a zone is not a known IANA zone, print an error that names it on standard error and exit with status
1 before printing anything. If the file cannot be read or is not such JSON, exit with status 1.
""",
    example="""
For {"zones": ["Europe/Berlin", "America/New_York"], "meetings": [{"title": "Standup", "start":
"2026-03-29T00:30:00Z", "minutes": 90}]} (Berlin moves its clocks forward at 01:00 UTC that day):

    $ PROG meetings.json
    Standup
      Europe/Berlin: 2026-03-29 01:30-04:00 (UTC+01:00)
      America/New_York: 2026-03-28 20:30-22:00 (UTC-04:00)
""",
    cases=[
        case("daylight saving", ["m.json"], {"stdout": OUT1}, files={"m.json": json.dumps(MEET1)}),
        case("odd offsets, days later", ["m.json"], {"stdout": OUT2}, files={"m.json": json.dumps(MEET2)}),
        case("unknown zone", ["m.json"], {"exit": 1, "stdout": "", "stderr_contains": ["Mars/Olympus"]},
             files={"m.json": json.dumps({"zones": ["UTC", "Mars/Olympus"], "meetings": MEET1["meetings"]})}),
        case("missing file", ["nope.json"], {"exit": 1}),
        case("many meetings", ["m.json"], {"stdout": tz_oracle(TZ_BIG)}, files={"m.json": json.dumps(TZ_BIG, indent=1)}),
    ],
)

# ---- 009 checksums ------------------------------------------------------------------------------

BIN = bytes(range(256)) * 4
CK = {"a.txt": "hello\n", "empty": "", "my file.txt": "spaced name\n"}
CKB = {"bin.dat": __import__("base64").b64encode(BIN).decode()}
H_A, H_E, H_S, H_B = sha(b"hello\n"), sha(b""), sha(b"spaced name\n"), sha(BIN)
SUMS = (f"{H_A.upper()}  a.txt\n{sha(b'other')}  my file.txt\n\n{H_B}  bin.dat\n{H_A}  gone.txt\n"
        f"{H_A} a.txt\nnot a line\n{H_E}  empty\n")

task(
    id="009-checksums", title="SHA-256 checksums", group="cli", difficulty="medium",
    tags=["cli", "hashing", "files", "bytes"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG sum FILE...` or `PROG check SUMS_FILE`

`sum`: for each FILE, in order, print `HASH  FILE`: the lowercase hex SHA-256 of the file's bytes (any
bytes, not only text), two spaces, and the name as given. A file that cannot be read: print
`checksum: FILE: cannot read` on standard error, go on with the others, and exit with status 1 at the
end.

`check`: SUMS_FILE holds lines in the format `sum` prints (names relative to the working directory).
Blank lines are skipped. A line is well formed when it is 64 hex digits (either case), two spaces and a
non-empty name. For each line, in order, print one of:

    NAME: OK            the file's SHA-256 is the one given
    NAME: FAILED        it is another
    NAME: MISSING       the file cannot be read
    line N: malformed   the line is not well formed (N counts every line of SUMS_FILE from 1)

then `summary: A OK, B FAILED, C MISSING, D malformed`. Exit with status 0 if every line was OK, else 1.
If SUMS_FILE cannot be read, or the arguments are wrong, exit with status 1.
""",
    example=f"""
    $ printf 'hello\\n' > a.txt
    $ PROG sum a.txt
    {H_A}  a.txt
""",
    cases=[
        case("sum", ["sum", "a.txt", "bin.dat", "empty", "my file.txt"],
             {"stdout": f"{H_A}  a.txt\n{H_B}  bin.dat\n{H_E}  empty\n{H_S}  my file.txt\n"}, files=CK, files_b64=CKB),
        case("sum with a missing file", ["sum", "nope", "a.txt"],
             {"stdout": f"{H_A}  a.txt\n", "exit": 1, "stderr_contains": ["nope"]}, files=CK),
        case("check", ["check", "SUMS"], {"stdout": "a.txt: OK\nmy file.txt: FAILED\nbin.dat: OK\ngone.txt: MISSING\n"
                                                    "line 6: malformed\nline 7: malformed\nempty: OK\n"
                                                    "summary: 3 OK, 1 FAILED, 1 MISSING, 2 malformed\n", "exit": 1},
             files=dict(CK, SUMS=SUMS), files_b64=CKB),
        case("check all ok", ["check", "SUMS"], {"stdout": "a.txt: OK\nmy file.txt: OK\n"
                                                           "summary: 2 OK, 0 FAILED, 0 MISSING, 0 malformed\n"},
             files=dict(CK, SUMS=f"{H_A}  a.txt\n{H_S}  my file.txt\n")),
        case("check missing sums file", ["check", "NOPE"], {"exit": 1}),
        case("large file", ["sum", "big.bin"], {"stdout": f"{sha(gen_bytes(8 << 20, 9))}  big.bin\n"},
             files_gen={"big.bin": {"size": 8 << 20, "seed": 9}}),
    ],
)

# ---- 010 access log -----------------------------------------------------------------------------

ACCESS = """203.0.113.9 - - [10/Oct/2026:13:55:36 +0200] "GET /api/items?id=3 HTTP/1.1" 200 2326 0.120
203.0.113.9 - alice [10/Oct/2026:13:59:01 +0200] "POST /login HTTP/1.1" 200 512 0.300
198.51.100.4 - - [10/Oct/2026:07:10:00 -0400] "GET /api/report HTTP/1.1" 500 - 2.300
198.51.100.4 - - [10/Oct/2026:11:20:00 +0000] "GET /api/items HTTP/1.1" 200 100 0.050
this is not a log line
10.0.0.1 - - [10/Oct/2026:12:00:00 +0000] "GET / HTTP/1.1" 404 0 0.010
10.0.0.1 - - [10/Oct/2026:12:30:00 +0000] "POST /login HTTP/1.1" 500 12 1.5
10.0.0.1 - - [10/Oct/2026:12:31:00 +0000] "GET /api/items?page=2 HTTP/1.1" 200 90 0.2
"""
LOG_RE = (r'^(\S+) (\S+) (\S+) \[([0-9]{2})/(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)/([0-9]{4}):'
          r'([0-9]{2}):([0-9]{2}):([0-9]{2}) ([+-][0-9]{4})\] "(\S+) (\S+) (\S+)" ([0-9]{3}) ([0-9]+|-) '
          r'([0-9]+(\.[0-9]{1,3})?)$')
MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]


def access_oracle(text):
    rows, bad = [], 0
    for line in text.split("\n"):
        if line == "" :
            continue
        m = re.match(LOG_RE, line)
        if not m:
            bad += 1
            continue
        g = m.groups()
        off = int(g[9][1:3]) * 60 + int(g[9][3:5])
        off = off if g[9][0] == "+" else -off
        t = datetime.datetime(int(g[5]), MONTHS.index(g[4]) + 1, int(g[3]), int(g[6]), int(g[7]), int(g[8]))
        t -= datetime.timedelta(minutes=off)
        whole, _, frac = g[15].partition(".")
        ms = int(whole) * 1000 + int((frac + "000")[:3])
        rows.append({"method": g[10], "path": g[11].split("?")[0], "status": int(g[13]), "ms": ms, "hour": t.strftime("%Y-%m-%d %H")})
    if not rows:
        return f"requests: 0\nmalformed: {bad}\n"
    st, paths, hours = {}, {}, {}
    for r in rows:
        st[r["status"]] = st.get(r["status"], 0) + 1
        paths[r["path"]] = paths.get(r["path"], 0) + 1
        hours[r["hour"]] = hours.get(r["hour"], 0) + 1
    top = sorted(paths.items(), key=lambda kv: (-kv[1], kv[0].encode()))[:3]
    slow = max(rows, key=lambda r: r["ms"])
    times = sorted(r["ms"] for r in rows)
    n = len(times)
    k = (95 * n + 99) // 100
    busy = sorted(hours.items(), key=lambda kv: (-kv[1], kv[0]))[0]

    def f3(ms):
        return f"{ms // 1000}.{ms % 1000:03d}"
    out = [f"requests: {n}", "status: " + " ".join(f"{c}={st[c]}" for c in sorted(st)),
           "top paths: " + ", ".join(f"{p} ({c})" for p, c in top),
           f"slowest: {slow['method']} {slow['path']} {f3(slow['ms'])}", f"p95: {f3(times[k - 1])}",
           f"busiest hour: {busy[0]}:00 UTC ({busy[1]})", f"malformed: {bad}"]
    return "\n".join(out) + "\n"


assert access_oracle(ACCESS) == """requests: 7
status: 200=4 404=1 500=2
top paths: /api/items (3), /login (2), / (1)
slowest: GET /api/report 2.300
p95: 2.300
busiest hour: 2026-10-10 11:00 UTC (4)
malformed: 1
"""


def access_big():
    rnd = random.Random(10)
    lines = []
    for i in range(20000):
        t = datetime.datetime(2026, 12, 30, 0, 0) + datetime.timedelta(seconds=rnd.randint(0, 3 * 86400))
        off = rnd.choice(["+0000", "+0530", "-0800", "+1400", "-1100", "+0100"])
        p = rnd.choice(["/", "/a", "/b", "/api/x", "/api/y", "/login", "/z/z"]) + rnd.choice(["", "?q=1", "?a=b&c=d"])
        ms = rnd.randint(1, 5000)
        tm = f"{ms // 1000}.{ms % 1000:03d}" if rnd.random() < 0.7 else str(ms // 1000)
        line = (f'10.0.{i % 256}.{i % 7} - - [{t.day:02d}/{MONTHS[t.month - 1]}/{t.year}:{t:%H:%M:%S} {off}] '
                f'"{rnd.choice(["GET", "POST"])} {p} HTTP/1.1" {rnd.choice([200, 200, 301, 404, 500, 503])} '
                f'{rnd.choice(["-", str(rnd.randint(0, 9999))])} {tm}')
        if i % 1500 == 7:
            line = line.replace("[", "{")
        lines.append(line)
    text = "\n".join(lines) + "\n"
    return text, access_oracle(text)


BIG_ACCESS, BIG_ACCESS_OUT = access_big()

task(
    id="010-access-log", title="Web server log statistics", group="cli", difficulty="hard",
    tags=["cli", "parsing", "time", "statistics"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG LOG`

Each line of LOG is one request in the Common Log Format, followed by the response time in seconds:

    203.0.113.9 - - [10/Oct/2026:13:55:36 +0200] "GET /api/items?id=3 HTTP/1.1" 200 2326 0.120

A line is well formed when it matches this regular expression exactly:

    ^(\\S+) (\\S+) (\\S+) \\[([0-9]{2})/(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)/([0-9]{4}):([0-9]{2}):([0-9]{2}):([0-9]{2}) ([+-][0-9]{4})\\] "(\\S+) (\\S+) (\\S+)" ([0-9]{3}) ([0-9]+|-) ([0-9]+(\\.[0-9]{1,3})?)$

(day, month, year, hour, minute, second, UTC offset as `+HHMM`, method, target, protocol, status,
bytes, seconds). Any other non-empty line is malformed and counts only in `malformed`. Print:

    requests: 7
    status: 200=4 404=1 500=2
    top paths: /api/items (3), /login (2), / (1)
    slowest: GET /api/report 2.300
    p95: 2.300
    busiest hour: 2026-10-10 11:00 UTC (4)
    malformed: 1

- `status`: each status and its number of requests, sorted by status.
- `top paths`: the (at most three) paths with the most requests, most first, then by path in byte
  order. A path is the target up to its first `?`.
- `slowest`: the method, path and time of the slowest request (the first in the file on a tie).
- `p95`: the nearest-rank 95th percentile of the times: sort them ascending and take the k-th (from 1),
  where k is the smallest integer with 100 × k ≥ 95 × n (n requests).
- `busiest hour`: the hour, in UTC (the line's time minus its offset), with the most requests, the
  earliest one on a tie, as `YYYY-MM-DD HH:00 UTC (COUNT)`.
Times are printed with exactly three decimals. With no well-formed line, print only `requests: 0` and
the `malformed` line. If LOG cannot be read, exit with status 1.
""",
    example="""
For the eight lines in the hidden test "mixed" (one of them malformed), the output is the block above.
""",
    cases=[
        case("mixed", ["access.log"], {"stdout": access_oracle(ACCESS)}, files={"access.log": ACCESS}),
        case("only malformed", ["a.log"], {"stdout": "requests: 0\nmalformed: 2\n"},
             files={"a.log": "garbage\n1.2.3.4 - - [10/Foo/2026:13:55:36 +0200] \"GET / HTTP/1.1\" 200 1 0.1\n"}),
        case("empty", ["a.log"], {"stdout": "requests: 0\nmalformed: 0\n"}, files={"a.log": ""}),
        case("missing file", ["nope.log"], {"exit": 1}),
        case("large log", ["big.log"], {"stdout": BIG_ACCESS_OUT}, files={"big.log": BIG_ACCESS}),
    ],
)

# ---- 011 json to csv ----------------------------------------------------------------------------

J1 = ('[{"id": 1, "name": "Ada", "score": 9.5, "active": true},\n'
      ' {"id": 2, "name": "Lovelace, Ada", "tags": null, "score": 10.0},\n'
      ' {"name": " padded", "note": "say \\"hi\\"\\nbye", "id": 3, "active": false, "score": -0.25},\n'
      ' {}]')
J1_CSV = ('id,name,score,active,tags,note\n1,Ada,9.5,true,,\n2,"Lovelace, Ada",10,,,\n'
          '3," padded",-0.25,false,,"say ""hi""\nbye"\n,,,,,\n')
J4 = '[{"n": 12345678901234, "f": 0.001, "g": 123456.789, "s": "naïve ☃", "neg": -7, "z": 0}, {"s": "end "}]'
J4_CSV = 'n,f,g,s,neg,z\n12345678901234,0.001,123456.789,naïve ☃,-7,0\n,,,"end ",,\n'


def j2c_big():
    rnd = random.Random(11)
    keys = ["id", "name", "price", "qty", "ok", "note", "city", "x"]
    rows = []
    for i in range(5000):
        o = {}
        for k in rnd.sample(keys, rnd.randint(1, len(keys))):
            v = rnd.choice([rnd.randint(-10 ** 9, 10 ** 9), rnd.randint(0, 99999) / 4, "w" + str(rnd.randint(0, 99)),
                            "a, b", 'q"q', None, True, False, " s", "line\nbreak", rnd.randint(0, 9999) / 100])
            o[k] = v
        rows.append(o)
    text = json.dumps(rows)
    cols = []
    for o in rows:
        for k in o:
            if k not in cols:
                cols.append(k)

    def cell(v):
        if v is None:
            return ""
        if v is True:
            return "true"
        if v is False:
            return "false"
        if isinstance(v, int):
            return str(v)
        if isinstance(v, float):
            return str(int(v)) if v == int(v) else repr(v)
        if any(c in v for c in ',"\r\n') or v.startswith(" ") or v.endswith(" "):
            return '"' + v.replace('"', '""') + '"'
        return v
    out = ",".join(cols) + "\n" + "".join(",".join(cell(o.get(k)) for k in cols) + "\n" for o in rows)
    return text, out, len(rows), len(cols)


BIG_J, BIG_J_CSV, BIG_J_ROWS, BIG_J_COLS = j2c_big()

task(
    id="011-json-to-csv", title="Convert JSON records to CSV", group="cli", difficulty="medium",
    tags=["cli", "json", "csv", "files"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG INPUT_JSON OUTPUT_CSV`

INPUT_JSON holds an array of objects. Write OUTPUT_CSV with a header row of column names and then one
row per object, in order, and print `wrote N rows, M columns` on standard output.

The columns are every key that occurs in any object, in the order of first occurrence (the first
object's keys in the order of the text, then the new keys of the second object, and so on). A cell is
empty when the object lacks the key or the value is `null`. A string is written as it is; `true` and
`false` as those words; a number whose value is a whole number as its digits (`10.0` is `10`); any other
number in the shortest decimal form that reads back as the same 64-bit float, with no exponent (`9.5`,
`0.001`, `-0.25`; the tests keep such numbers between 0.001 and 10^12 in size).

CSV: fields are separated by `,` and every row, the last one too, ends with `\\n`. A field is quoted with
`"` when it contains `,`, `"`, `\\r` or `\\n`, or starts or ends with a space; inside the quotes each `"` is
doubled. An empty array gives an empty file (0 rows, 0 columns).

Errors (exit with status 1, a message on standard error, and no OUTPUT_CSV written): INPUT_JSON cannot
be read, is not valid JSON or is not an array of objects; a value is an object or an array (the message
must contain `row N`, N counting the objects from 1).
""",
    example="""
`in.json`: [{"id": 1, "name": "Lovelace, Ada", "score": 9.5}, {"id": 2, "active": true}]

    $ PROG in.json out.csv
    wrote 2 rows, 4 columns

`out.csv`:

    id,name,score,active
    1,"Lovelace, Ada",9.5,
    2,,,true
""",
    cases=[
        case("mixed", ["in.json", "out.csv"], {"stdout": "wrote 4 rows, 6 columns\n", "files": {"out.csv": J1_CSV}},
             files={"in.json": J1}),
        case("numbers and text", ["in.json", "out.csv"], {"stdout": "wrote 2 rows, 6 columns\n", "files": {"out.csv": J4_CSV}},
             files={"in.json": J4}),
        case("nested value", ["in.json", "out.csv"], {"exit": 1, "stderr_contains": ["row 2"], "absent": ["out.csv"]},
             files={"in.json": '[{"a": 1}, {"a": [1]}]'}),
        case("empty array", ["in.json", "out.csv"], {"stdout": "wrote 0 rows, 0 columns\n", "files": {"out.csv": ""}},
             files={"in.json": "[]"}),
        case("not an array", ["in.json", "out.csv"], {"exit": 1, "absent": ["out.csv"]}, files={"in.json": '{"a": 1}'}),
        case("bad json", ["in.json", "out.csv"], {"exit": 1, "absent": ["out.csv"]}, files={"in.json": '[{"a": 1}'}),
        case("large", ["in.json", "out.csv"],
             {"stdout": f"wrote {BIG_J_ROWS} rows, {BIG_J_COLS} columns\n", "files": {"out.csv": BIG_J_CSV}},
             files={"in.json": BIG_J}),
    ],
)

# ---- 012 duplicate files ------------------------------------------------------------------------

DUP = {"d/a.txt": "same\n", "d/sub/b.txt": "same\n", "d/.hidden/c.txt": "same\n", "d/u.txt": "unique",
       "d/e1": "", "d/e2": "", "d/s1": "abcd", "d/s2": "abce"}
DUPB = {"d/x.bin": __import__("base64").b64encode(BIN).decode(), "d/y/z.bin": __import__("base64").b64encode(BIN).decode()}


def dup_oracle(files):
    groups = {}
    for rel, data in files.items():
        if not data:
            continue
        groups.setdefault(data, []).append(rel)
    lines, wasted = [], 0
    gs = [sorted(v, key=lambda p: p.encode()) for v in groups.values() if len(v) > 1]
    gs.sort(key=lambda g: g[0].encode())
    for g in gs:
        data = [d for d, v in groups.items() if sorted(v, key=lambda p: p.encode()) == g][0]
        lines.append(f"{sha(data)[:12]} {len(data)}: {', '.join(g)}")
        wasted += len(data) * (len(g) - 1)
    return "\n".join(lines + [f"groups: {len(gs)}, wasted: {wasted} bytes"]) + "\n"


DUP_OUT = dup_oracle({"a.txt": b"same\n", "sub/b.txt": b"same\n", ".hidden/c.txt": b"same\n", "u.txt": b"unique",
                      "e1": b"", "e2": b"", "s1": b"abcd", "s2": b"abce", "x.bin": BIN, "y/z.bin": BIN})


def dup_big():
    rnd = random.Random(12)
    files = {}
    contents = [("blob%d" % i).encode() * rnd.randint(1, 40) for i in range(60)]
    for i in range(300):
        rel = "/".join([rnd.choice(["p", "q", "r-s", ".h"]) for _ in range(rnd.randint(0, 2))] + [f"n{i}.dat"])
        files[rel] = rnd.choice(contents)
    return {"big/" + k: v.decode() for k, v in files.items()}, dup_oracle(files)


DUP_BIG, DUP_BIG_OUT = dup_big()

task(
    id="012-duplicate-files", title="Find duplicate files", group="cli", difficulty="medium",
    tags=["cli", "files", "hashing", "paths"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG DIR`

Find the files under DIR, at any depth, that have exactly the same content. Hidden files and
directories (names starting with `.`) are included; symbolic links are ignored, neither listed nor
followed; empty files are ignored.

Print one line for each group of two or more files with the same content:

    `HASH12 SIZE: PATH, PATH, ...`

HASH12 is the first 12 hex digits (lowercase) of the content's SHA-256, SIZE its size in bytes, and the
PATHs are relative to DIR, with `/` between the parts, sorted in byte order. The groups are sorted by
their first path, in byte order. Then print `groups: G, wasted: W bytes`, where W adds up, over the
groups, SIZE × (the number of files in the group − 1). If DIR is not a directory that can be read, exit
with status 1.
""",
    example=f"""
With `d/a.txt` and `d/sub/b.txt` both holding `same` and a line end, and `d/u.txt` holding `unique`:

    $ PROG d
    {sha(b"same\n")[:12]} 5: a.txt, sub/b.txt
    groups: 1, wasted: 5 bytes
""",
    cases=[
        case("groups", ["d"], {"stdout": DUP_OUT}, files=DUP, files_b64=DUPB, symlinks={"d/link.txt": "a.txt"}),
        case("no duplicates", ["d"], {"stdout": "groups: 0, wasted: 0 bytes\n"},
             files={"d/a": "1", "d/b": "2", "d/c": "", "d/e": ""}),
        case("missing dir", ["nope"], {"exit": 1}),
        case("many files", ["big"], {"stdout": DUP_BIG_OUT}, files=DUP_BIG),
    ],
)

# ---- 013 template -------------------------------------------------------------------------------

VARS = {"user": {"name": "  Ada ", "id": 7, "admin": True, "nick": None, "neg": -5, "big": 12345678901234},
        "site": "Example", "f": 1.5}
TPL = ("Hello {{user.name|trim}}!\nID={{ user.id }} admin={{user.admin}} nick=[{{user.nick}}]\n"
       "{{ site | upper }} / {{site|lower|upper}} {{site|lower}}\nbraces: { } }} {x} {{user.neg}} {{user.big}}\n"
       "héllo ☃ {{ user.name | upper | trim }}.\n")
TPL_OUT = ("Hello Ada!\nID=7 admin=true nick=[]\nEXAMPLE / EXAMPLE example\nbraces: { } }} {x} -5 12345678901234\n"
           "héllo ☃ ADA.\n")
V = {"vars.json": json.dumps(VARS)}

task(
    id="013-template", title="Fill in a text template", group="cli", difficulty="medium",
    tags=["cli", "stdin", "json", "parsing"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG VARS_JSON` (the template comes on standard input)

Print the template from standard input with its placeholders filled in from VARS_JSON, a file holding a
JSON object.

A placeholder is `{{`, optional spaces, a path, then any number of `| FILTER` (with optional spaces
around the `|`), optional spaces, and `}}`. A path is one or more keys joined by `.` (`user.name`),
each key made of ASCII letters, digits and `_`; it looks the keys up in nested objects. A filter is
`upper` or `lower` (change the case; the tests change only ASCII letters) or `trim` (remove spaces, tabs
and line ends at both ends); filters apply from left to right.

A string value is printed as it is, an integer number as its digits, `true` and `false` as those words,
and `null` as nothing. Text outside the placeholders is copied as it is, line ends included; a `{` or a
`}` that is not part of `{{` is ordinary text.

Errors: print the message on standard error, print nothing on standard output, and exit with status 1:
- a path that does not exist in VARS: `missing variable: PATH`;
- a value that is an object, an array or a number with a fraction: `not printable: PATH`;
- an unknown filter: `unknown filter: NAME`;
- a `{{` that does not start a placeholder of the form above (no `}}`, an empty path, a bad key, two
  words): `bad placeholder at line N`, N being the line (from 1) where that `{{` is;
- VARS_JSON cannot be read or is not a JSON object.
""",
    example="""
`vars.json`: {"user": {"name": "  Ada ", "id": 7}, "site": "Example"}

    $ printf 'Hi {{ user.name | trim }} (#{{user.id}}) at {{site|upper}}\\n' | PROG vars.json
    Hi Ada (#7) at EXAMPLE
""",
    cases=[
        case("fill", ["vars.json"], {"stdout": TPL_OUT}, files=V, stdin=TPL),
        case("missing variable", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["user.age"]},
             files=V, stdin="Hi {{user.name}}\n{{user.age}}\n"),
        case("path through a string", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["site.x"]},
             files=V, stdin="{{site.x}}"),
        case("object", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["not printable"]},
             files=V, stdin="x {{ user }}"),
        case("fraction", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["not printable"]},
             files=V, stdin="{{f}}"),
        case("unknown filter", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["title"]},
             files=V, stdin="{{site|title}}"),
        case("bad placeholder", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["line 3"]},
             files=V, stdin="line1\n{{ site }}\n{{ si te }}\n"),
        case("unclosed", ["vars.json"], {"exit": 1, "stdout": "", "stderr_contains": ["line 2"]},
             files=V, stdin="ok {{site}}\n{{ site\n"),
        case("empty template", ["vars.json"], {"stdout": ""}, files=V, stdin=""),
        case("missing vars file", ["nope.json"], {"exit": 1, "stdout": ""}, stdin="x"),
        case("long template", ["vars.json"], {"stdout": "Example 7\n" * 5000}, files=V,
             stdin="{{site}} {{user.id}}\n" * 5000),
    ],
)

# ---- 014 business days --------------------------------------------------------------------------

HOL = {"h.txt": "# 2026/27\n2026-12-25 Christmas\n2026-12-26 Boxing Day\n\n2027-01-01 New Year\n"}
WD = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]


def bdays(a, b, hol):
    d = a
    months = {}
    while d <= b:
        k = d.strftime("%Y-%m")
        months.setdefault(k, 0)
        if d.weekday() < 5 and d not in hol:
            months[k] += 1
        d += datetime.timedelta(days=1)
    n = b + datetime.timedelta(days=1)
    while n.weekday() >= 5 or n in hol:
        n += datetime.timedelta(days=1)
    out = [f"{k}: {v}" for k, v in months.items()] + [f"total: {sum(months.values())}",
                                                      f"next: {n.isoformat()} {WD[n.weekday()]}"]
    return "\n".join(out) + "\n"


D = datetime.date
assert bdays(D(2026, 12, 20), D(2027, 1, 5), {D(2026, 12, 25), D(2026, 12, 26), D(2027, 1, 1)}) == \
    "2026-12: 8\n2027-01: 2\ntotal: 10\nnext: 2027-01-06 Wed\n"

task(
    id="014-business-days", title="Count business days", group="cli", difficulty="medium",
    tags=["cli", "dates", "calendar"],
    drics_allow=FILE_GRANT,
    description="""
Usage: `PROG FROM TO HOLIDAYS_FILE`

FROM and TO are dates written `YYYY-MM-DD` (four, two and two digits). HOLIDAYS_FILE holds one holiday
per line: a date in the same form, optionally followed by a space and a name. Blank lines and lines
starting with `#` are ignored.

Count the business days from FROM to TO, both included: Monday to Friday, except the holidays. Print
one line for each calendar month the range touches, in order, as `YYYY-MM: N` (N may be 0), then
`total: N`, then `next: YYYY-MM-DD Www`, the first business day after TO and its weekday (`Mon`, `Tue`,
`Wed`, `Thu` or `Fri`).

Errors (exit with status 1, a message on standard error, nothing on standard output): FROM or TO is not
a real date in that form (`2026-02-30`, `2026-1-5`), FROM is after TO, a holidays line does not start
with a real date followed by the end of the line or a space (the message must contain `line N`, N
counting the file's lines from 1), or HOLIDAYS_FILE cannot be read.
""",
    example="""
`h.txt` holds `2026-12-25 Christmas`, `2026-12-26 Boxing Day` and `2027-01-01 New Year`.

    $ PROG 2026-12-20 2027-01-05 h.txt
    2026-12: 8
    2027-01: 2
    total: 10
    next: 2027-01-06 Wed
""",
    cases=[
        case("holidays", ["2026-12-20", "2027-01-05", "h.txt"],
             {"stdout": "2026-12: 8\n2027-01: 2\ntotal: 10\nnext: 2027-01-06 Wed\n"}, files=HOL),
        case("leap year", ["2028-02-25", "2028-03-01", "h.txt"],
             {"stdout": "2028-02: 3\n2028-03: 1\ntotal: 4\nnext: 2028-03-02 Thu\n"}, files={"h.txt": ""}),
        case("next skips a holiday", ["2026-12-24", "2026-12-24", "h.txt"],
             {"stdout": "2026-12: 1\ntotal: 1\nnext: 2026-12-28 Mon\n"}, files=HOL),
        case("a month with none", ["2026-01-31", "2026-02-02", "h.txt"],
             {"stdout": "2026-01: 0\n2026-02: 1\ntotal: 1\nnext: 2026-02-03 Tue\n"}, files={"h.txt": "# none\n"}),
        case("not a date", ["2026-02-30", "2026-03-01", "h.txt"], {"exit": 1, "stdout": ""}, files=HOL),
        case("short month", ["2026-1-5", "2026-03-01", "h.txt"], {"exit": 1, "stdout": ""}, files=HOL),
        case("from after to", ["2026-03-02", "2026-03-01", "h.txt"], {"exit": 1, "stdout": ""}, files=HOL),
        case("bad holiday line", ["2026-03-01", "2026-03-31", "h.txt"], {"exit": 1, "stdout": "", "stderr_contains": ["line 2"]},
             files={"h.txt": "2026-03-02 ok\n2026-13-01 bad\n"}),
        case("missing holidays file", ["2026-03-01", "2026-03-31", "nope.txt"], {"exit": 1, "stdout": ""}),
        case("five years", ["2026-01-01", "2030-12-31", "h.txt"],
             {"stdout": bdays(D(2026, 1, 1), D(2030, 12, 31), {D(2026, 12, 25), D(2026, 12, 26), D(2027, 1, 1)})},
             files=HOL),
    ],
)
