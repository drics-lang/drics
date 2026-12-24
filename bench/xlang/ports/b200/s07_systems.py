"""DricsBench 200 specs, batch G (157-170): effects with a pure core, effect variables, generic
helpers, closures, and records/enums modelling in larger programs. All tier 2, hard."""
from lib200 import task, ex, Fn, Err


def pyfail(msg):
    """A Python expression that raises ValueError(msg) (msg is Python source for a str)."""
    return f"(_ for _ in ()).throw(ValueError({msg}))"


# ---------------------------------------------------------------- 157 data

def _log_lines(n):
    levels = ["DEBUG", "INFO", "WARNING", "CRITICAL", "INFO"]
    srcs = ["api", "db", "cache", "auth-2", "web", "queue"]
    out = []
    for i in range(n):
        out.append(f"{(i * 37) % 100000} {levels[(i * 7) % 5]} {srcs[(i * 5) % 6]}: event {i} took {i % 97} ms")
        if i % 250 == 0:
            out.append("")
    return "\n".join(out) + "\n"


LOG_FILES = {
    "index.txt": "app.log\ndb.log\n\n  app.log  \n",
    "app.log": "10 INFO web: started\n12 WARNING web: slow: 900 ms\n15 DEBUG cache: miss\n\n20 CRITICAL web: down\n",
    "db.log": "11 INFO db: open\n30 WARNING db: lock wait\n7 DEBUG db: \n",
    "missing-index.txt": "app.log\nnope.log\ndb.log\n",
    "bad-index.txt": "db.log\nbad.log\nworse.log\n",
    "bad.log": "1 INFO a: ok\n   \n3 INFO Web: oops\n",
    "worse.log": "x INFO a: b\n",
    "empty.txt": "",
    "blank-index.txt": "\n   \n\n",
    "big-index.txt": "big1.log\nbig2.log\nbig1.log\n",
    "big1.log": _log_lines(1500),
    "big2.log": _log_lines(1700),
}

# ---------------------------------------------------------------- 158 data

FLAG_ENV = {
    "DRICSBENCH_FLAG_DARK_MODE": "on",
    "DRICSBENCH_FLAG_LEGACY": "off",
    "DRICSBENCH_FLAG_BETA": "groups:beta|staff",
    "DRICSBENCH_FLAG_NEW_CHECKOUT": "percent:60;!users:mallory",
    "DRICSBENCH_FLAG_ADMIN_PANEL": "users:root|alice;groups:staff",
    "DRICSBENCH_FLAG_BROKEN": "percent:150",
    "DRICSBENCH_FLAG_ODD": "on;nope",
}

# ---------------------------------------------------------------- 160 functions

ST_UPPER = Fn(
    'fn(k: Int, s: Str) -> Result<Str, Str> { if s.is_empty() { Err("empty") } else if k == 0 { Ok(s.upper()) } else { Ok(s + "!") } }',
    f'lambda k, s: {pyfail(chr(34) + "empty" + chr(34))} if s == "" else (s.upper() if k == 0 else s + "!")',
    '|k: i64, s: String| -> Result<String, String> { if s.is_empty() { Err("empty".to_string()) } else if k == 0 { Ok(s.to_uppercase()) } else { Ok(s + "!") } }',
    '(k, s) => { if (s === "") throw new Error("empty"); return k === 0 ? s.toUpperCase() : s + "!"; }',
    'func(k int, s string) (string, error) { if s == "" { return "", fmt.Errorf("empty") }; if k == 0 { return strings.ToUpper(s), nil }; return s + "!", nil }')

# stage 0: must be digits; stage 1: double; stage 2: fails when above 100; later stages: add one
ST_NUM = Fn(
    'fn(k: Int, s: Str) -> Result<Str, Str> { if s.is_empty() or not s.chars().all(fn(c) { c >= "0" and c <= "9" }) { return Err("not a number: ${s}") }; let n = s.parse_int()?; if k == 1 { Ok((n * 2).to_str()) } else if k == 2 and n > 100 { Err("too big: ${n}") } else if k >= 3 { Ok((n + 1).to_str()) } else { Ok(n.to_str()) } }',
    f'lambda k, s: {pyfail(chr(34) + "not a number: " + chr(34) + " + s")} if not (s.isascii() and s.isdigit()) else (str(int(s) * 2) if k == 1 else ({pyfail("f" + chr(34) + "too big: {int(s)}" + chr(34))} if k == 2 and int(s) > 100 else (str(int(s) + 1) if k >= 3 else str(int(s)))))',
    '|k: i64, s: String| -> Result<String, String> { if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) { return Err(format!("not a number: {}", s)); } let n: i64 = s.parse().unwrap(); if k == 1 { Ok((n * 2).to_string()) } else if k == 2 && n > 100 { Err(format!("too big: {}", n)) } else if k >= 3 { Ok((n + 1).to_string()) } else { Ok(n.to_string()) } }',
    '(k, s) => { if (!/^[0-9]+$/.test(s)) throw new Error("not a number: " + s); const n = Number(s); if (k === 1) return String(n * 2); if (k === 2 && n > 100) throw new Error("too big: " + n); if (k >= 3) return String(n + 1); return String(n); }',
    'func(k int, s string) (string, error) { n := 0; if s == "" { return "", fmt.Errorf("not a number: %s", s) }; for _, c := range s { if c < \'0\' || c > \'9\' { return "", fmt.Errorf("not a number: %s", s) }; n = n*10 + int(c-\'0\') }; if k == 1 { return fmt.Sprint(n * 2), nil }; if k == 2 && n > 100 { return "", fmt.Errorf("too big: %d", n) }; if k >= 3 { return fmt.Sprint(n + 1), nil }; return fmt.Sprint(n), nil }')

ST_ENV = Fn(
    'fn(k: Int, s: Str) -> Result<Str, Str> uses Env { if s == "bad" { Err("bad at ${k}") } else { Ok(s + env_var("DRICSBENCH_STAGE_SUFFIX").unwrap_or("?")) } }',
    f'lambda k, s: {pyfail("f" + chr(34) + "bad at {k}" + chr(34))} if s == "bad" else s + os.environ.get("DRICSBENCH_STAGE_SUFFIX", "?")',
    '|k: i64, s: String| -> Result<String, String> { if s == "bad" { Err(format!("bad at {}", k)) } else { Ok(s + &std::env::var("DRICSBENCH_STAGE_SUFFIX").unwrap_or("?".to_string())) } }',
    '(k, s) => { if (s === "bad") throw new Error("bad at " + k); return s + (process.env.DRICSBENCH_STAGE_SUFFIX ?? "?"); }',
    'func(k int, s string) (string, error) { if s == "bad" { return "", fmt.Errorf("bad at %d", k) }; v, ok := os.LookupEnv("DRICSBENCH_STAGE_SUFFIX"); if !ok { v = "?" }; return s + v, nil }')

# fails on item "x" + digit d at stage d; otherwise appends the stage number
ST_TAG = Fn(
    'fn(k: Int, s: Str) -> Result<Str, Str> { if s.starts_with("x${k}") { Err("tag ${k}") } else { Ok(s + "${k}") } }',
    f'lambda k, s: {pyfail("f" + chr(34) + "tag {k}" + chr(34))} if s.startswith(f"x{{k}}") else s + str(k)',
    '|k: i64, s: String| -> Result<String, String> { if s.starts_with(&format!("x{}", k)) { Err(format!("tag {}", k)) } else { Ok(format!("{}{}", s, k)) } }',
    '(k, s) => { if (s.startsWith("x" + k)) throw new Error("tag " + k); return s + k; }',
    'func(k int, s string) (string, error) { if strings.HasPrefix(s, fmt.Sprintf("x%d", k)) { return "", fmt.Errorf("tag %d", k) }; return fmt.Sprintf("%s%d", s, k), nil }')

ST_ID = Fn('fn(k: Int, s: Str) -> Result<Str, Str> { Ok(s) }', 'lambda k, s: s',
           '|_k: i64, s: String| -> Result<String, String> { Ok(s) }', '(k, s) => s',
           'func(k int, s string) (string, error) { return s, nil }')

# ---------------------------------------------------------------- 162 functions


def sale_field(field, typ):
    d = {"Str": "Str", "Int": "Int"}[typ]
    return Fn(f"fn(s: Sale) -> {d} {{ s.{field} }}", f"lambda s: s.{field}",
              f"|s: Sale| s.{field}", f"(s) => s.{field}",
              f"func(s Sale) {'string' if typ == 'Str' else 'int'} {{ return s.{field} }}")


K_REGION = sale_field("region", "Str")
K_PRODUCT = sale_field("product", "Str")
A_UNITS = sale_field("units", "Int")
K_BOTH = Fn('fn(s: Sale) -> Str { s.region + "/" + s.product }', 'lambda s: s.region + "/" + s.product',
            '|s: Sale| format!("{}/{}", s.region, s.product)', '(s) => s.region + "/" + s.product',
            'func(s Sale) string { return s.region + "/" + s.product }')
A_REVENUE = Fn('fn(s: Sale) -> Int { s.units * s.price }', 'lambda s: s.units * s.price', '|s: Sale| s.units * s.price',
               '(s) => s.units * s.price', 'func(s Sale) int { return s.units * s.price }')
A_REFUND = Fn('fn(s: Sale) -> Int { if s.units < 0 { s.units * s.price } else { 0 } }',
              'lambda s: s.units * s.price if s.units < 0 else 0',
              '|s: Sale| if s.units < 0 { s.units * s.price } else { 0 }',
              '(s) => s.units < 0 ? s.units * s.price : 0',
              'func(s Sale) int { if s.units < 0 { return s.units * s.price }; return 0 }')


def sale(r, p, u, pr):
    return {"region": r, "product": p, "units": u, "price": pr}


SALES = [sale("north", "tea", 3, 4), sale("south", "tea", 1, 4), sale("north", "cake", 2, 10),
         sale("east", "tea", 5, 4), sale("south", "cake", 1, 10), sale("north", "tea", -1, 4)]


def big_sales(n):
    regions = ["north", "south", "east", "west", "centre", "isles", "coast"]
    prods = [f"p{j:02d}" for j in range(40)]
    return [sale(regions[(i * 3) % 7], prods[(i * 11) % 40], (i * 13) % 9 - 1, 1 + (i * 7) % 50) for i in range(n)]


# ---------------------------------------------------------------- 163 functions

def att(drics_cond, py_cond, rs_cond, ts_cond, go_cond, msg="timeout"):
    """Succeeds with "v<k>" when the condition on k holds, else fails with msg."""
    return Fn(f'fn(k: Int) -> Result<Str, Str> {{ if {drics_cond} {{ Ok("v${{k}}") }} else {{ Err("{msg}") }} }}',
              f'lambda k: f"v{{k}}" if {py_cond} else {pyfail(chr(34) + msg + chr(34))}',
              f'|k: i64| -> Result<String, String> {{ if {rs_cond} {{ Ok(format!("v{{}}", k)) }} else {{ Err("{msg}".to_string()) }} }}',
              f'(k) => {{ if ({ts_cond}) return "v" + k; throw new Error("{msg}"); }}',
              f'func(k int) (string, error) {{ if {go_cond} {{ return fmt.Sprintf("v%d", k), nil }}; return "", fmt.Errorf("{msg}") }}')


def att_ge(n, msg="timeout"):
    return att(f"k >= {n}", f"k >= {n}", f"k >= {n}", f"k >= {n}", f"k >= {n}", msg)


ATT_FATAL = Fn('fn(k: Int) -> Result<Str, Str> { if k < 3 { Err("busy ${k}") } else { Err("fatal: disk full") } }',
               f'lambda k: {pyfail("f" + chr(34) + "busy {k}" + chr(34))} if k < 3 else {pyfail(chr(34) + "fatal: disk full" + chr(34))}',
               '|k: i64| -> Result<String, String> { if k < 3 { Err(format!("busy {}", k)) } else { Err("fatal: disk full".to_string()) } }',
               '(k) => { if (k < 3) throw new Error("busy " + k); throw new Error("fatal: disk full"); }',
               'func(k int) (string, error) { if k < 3 { return "", fmt.Errorf("busy %d", k) }; return "", fmt.Errorf("fatal: disk full") }')
ATT_ENV = Fn('fn(k: Int) -> Result<Str, Str> uses Env { let need = env_var("DRICSBENCH_RETRY_AFTER").unwrap_or("99").parse_int().unwrap_or(99); if k >= need { Ok("v${k}") } else { Err("not yet ${k}") } }',
             f'lambda k: f"v{{k}}" if k >= int(os.environ.get("DRICSBENCH_RETRY_AFTER", "99")) else {pyfail("f" + chr(34) + "not yet {k}" + chr(34))}',
             '|k: i64| -> Result<String, String> { let need: i64 = std::env::var("DRICSBENCH_RETRY_AFTER").unwrap_or("99".to_string()).parse().unwrap_or(99); if k >= need { Ok(format!("v{}", k)) } else { Err(format!("not yet {}", k)) } }',
             '(k) => { const need = Number(process.env.DRICSBENCH_RETRY_AFTER ?? "99"); if (k >= need) return "v" + k; throw new Error("not yet " + k); }',
             'func(k int) (string, error) { need := 99; if v, ok := os.LookupEnv("DRICSBENCH_RETRY_AFTER"); ok { fmt.Sscan(v, &need) }; if k >= need { return fmt.Sprintf("v%d", k), nil }; return "", fmt.Errorf("not yet %d", k) }')


def pol(m, b, mx, bud):
    return {"max_attempts": m, "base_delay": b, "max_delay": mx, "budget": bud}


# ---------------------------------------------------------------- 164 data

def _kv_big(n):
    out = []
    for i in range(n):
        k = f"k{(i * 7) % 50}"
        r = i % 10
        if r == 0:
            out.append("begin")
        elif r == 9:
            out.append("rollback" if (i // 10) % 3 == 0 else "commit")
        elif r in (1, 2, 3):
            out.append(f"incr c{(i * 3) % 20} {(i % 13) - 6}")
        elif r == 4:
            out.append(f"del {k}")
        elif r == 5:
            out.append(f"# note {i}")
        else:
            out.append(f"set {k} value {i} here")
    return "\n".join(out) + "\n"


KV_FILES = {
    "cmds.txt": "set name Ada Lovelace\nset lang drics\nincr visits 2\n# a comment\n\nincr visits 3\ndel lang\n",
    "tx.txt": "set a 1\nbegin\nset a 2\nset b x\nbegin\ndel a\nrollback\ncommit\nbegin\nincr a 10\nrollback\n",
    "bad.txt": "set a 1\nincr a 1\nset a one\nincr a 1\n",
    "open.txt": "begin\nset a 1\n",
    "empty.txt": "",
    "big.txt": _kv_big(3000),
}

# ---------------------------------------------------------------- 165 data


def rel(name, version, deps=()):
    return {"name": name, "version": version, "deps": list(deps)}


RELEASES = [rel("app", "1.0.0", ["web ^2.1.0", "log <2.0.0"]), rel("web", "2.0.0", ["log =1.0.0"]),
            rel("web", "2.3.1", ["log ^1.2.0", "json *"]), rel("web", "3.0.0"),
            rel("log", "1.0.0"), rel("log", "1.2.5"), rel("log", "1.10.0"), rel("log", "2.0.0"),
            rel("json", "0.9.0"), rel("json", "0.10.2")]


def big_releases(n):
    out = []
    for i in range(n):
        for v in ("1.0.0", "1.1.0", "1.2.3", "2.0.0"):
            deps = []
            if i + 1 < n:
                deps.append(f"p{i + 1:03d} ^1.0.0")
            if i + 7 < n:
                deps.append(f"p{i + 7:03d} >=1.1.0,<2.0.0")
            out.append(rel(f"p{i:03d}", v, deps))
    return out


# ---------------------------------------------------------------- 166 data


def game(start, target, win, rounds):
    return {"start": start, "target": target, "win_percent": win, "max_rounds": rounds}


# ---------------------------------------------------------------- 167 data

CRLF = "\r\n"


def req(*lines, body=""):
    return CRLF.join(lines) + CRLF + CRLF + body


# ---------------------------------------------------------------- 168 data


def _editor_big(n):
    out = []
    for i in range(n):
        r = (i * 7) % 11
        if r < 4:
            out.append(f"type w{i % 10}")
        elif r == 4:
            out.append(f"left {i % 5}")
        elif r == 5:
            out.append(f"backspace {i % 4 + 1}")
        elif r == 6:
            out.append("undo")
        elif r == 7:
            out.append("redo")
        elif r == 8:
            out.append(f"right {i % 3 + 1}")
        elif r == 9:
            out.append(f"delete {i % 2 + 1}")
        else:
            out.append("home" if i % 2 else "end")
    return out


# ---------------------------------------------------------------- 169 data


def _league(n):
    teams = [f"Team {chr(65 + i % 26)}{i // 26}" for i in range(n)]
    out = []
    for i in range(n):
        for j in range(n):
            if i != j:
                a = (i * 7 + j * 3) % 4
                b = (i * 5 + j * 11) % 4
                out.append(f"{teams[i]} {a}-{b} {teams[j]}")
    return "\n".join(out)


# ---------------------------------------------------------------- 170 data

def _csv(rows):
    return "id,date,amount\n" + "".join(f"{a},{b},{c}\n" for a, b, c in rows)


def _big_csv(n, shift):
    rows = []
    for i in range(n):
        if (i + shift) % 97 == 0:
            continue
        cents = (i * 7919 + (shift if i % 50 == 0 else 0)) % 500000 - 20000
        sign = "-" if cents < 0 else ""
        c = abs(cents)
        rows.append((f"T{i:05d}", f"2026-{1 + i % 12:02d}-{1 + i % 28:02d}", f"{sign}{c // 100}.{c % 100:02d}"))
    return _csv(rows)


REC_FILES = {
    "bank.csv": _csv([("t1", "2026-01-02", "12.50"), ("t2", "2026-01-03", "-4.00"), ("t3", "2026-01-05", "100.00"),
                      ("t5", "2026-01-09", "0.99")]),
    "ledger.csv": _csv([("t3", "2026-01-05", "100.00"), ("t1", "2026-01-02", "12.05"), ("t4", "2026-01-07", "7.25"),
                        ("t2", "2026-01-04", "-4.00")]),
    "same.csv": _csv([("a", "2026-03-01", "1.00"), ("b", "2026-03-02", "2.00")]),
    "badhead.csv": "id,amount,date\na,2026-01-01,1.00\n",
    "empty.csv": "",
    "fields.csv": "id,date,amount\na,2026-01-01,1.00\n\nb,2026-01-02\n",
    "dup.csv": "id,date,amount\na,2026-01-01,1.00\nb,2026-01-01,1.00\na,2026-01-02,3.00\n",
    "amount.csv": "id,date,amount\na,2026-01-01,1.5\n",
    "date.csv": "id,date,amount\na,2026-1-01,1.50\n",
    "noid.csv": "id,date,amount\n,2026-01-01,1.50\n",
    "headonly.csv": "id,date,amount\n",
    "bigbank.csv": _big_csv(2500, 0),
    "bigledger.csv": _big_csv(2500, 3),
}


SPECS = [
# ======================================================================== 157
task("157-log-analyzer", "Summarize log files listed in an index", "hard",
     "fn analyze_logs(index_path: Str) -> Result<List<Str>, Str> uses File",
     """<<types>>Write two functions.

parse_log_line(line) parses one log line of the form `TIME LEVEL SOURCE: MESSAGE`, for example
"1042 WARNING db: slow query". Check these rules in this order and return the first error:
1. the line must contain a space; TIME is the text before the first space. No space gives
<<errv:missing level>>.
2. TIME must be 1 to 9 ASCII digits (leading zeros allowed, so "007" is 7), else <<errv:bad time>>.
3. The text after the first space must contain another space; LEVEL is the text up to that space.
No space gives <<errv:missing source>>.
4. LEVEL must be exactly DEBUG, INFO, WARNING or CRITICAL (the variants Debug, Info, Warning, Critical),
else <<errv:bad level LEVEL>> with LEVEL as found (it may be empty).
5. The text after LEVEL's space must contain ": " (a colon and a space); SOURCE is the text before
the first ": ". No ": " gives <<errv:missing message>>.
6. SOURCE must be one or more characters, each a lowercase ASCII letter, an ASCII digit or `-`, else
<<errv:bad source>>.
MESSAGE is everything after the first ": " after the level, kept exactly (it may be empty and may
contain ": " again). Nothing is trimmed: the line is parsed exactly as given.

analyze_logs(index_path) reads the index file at index_path. Split it into lines on "\\n"; trim
spaces and tabs from both ends of each line; skip lines that are then empty; every other line is the
NAME of a log file. A NAME listed again after its first appearance is skipped. The log file's path is
index_path up to and including its last `/`, followed by NAME. Read the log files in index order and
parse every line of each one, split on "\\n", skipping lines that are empty or contain only spaces;
every other line goes through parse_log_line exactly as it is.

The result has one line per distinct SOURCE, in code-point order of SOURCE:
"SOURCE entries=N warning=W critical=C first=T1 last=T2", where N is the number of entries from that
source, W and C the number of them with level WARNING and CRITICAL, and T1 and T2 the smallest and
largest TIME among them. A last line follows: "TOTAL entries=N files=F", with the number of entries
and the number of distinct log files read. An index with no names gives just
["TOTAL entries=0 files=0"].

Errors, the first one met in reading order: the index cannot be read: <<errv:cannot read INDEX_PATH>>
(the path as given); a log file cannot be read: <<errv:cannot read NAME>>; a line that does not parse:
<<errv:NAME:N: MESSAGE>>, where N is the line's 1-based number in its file (skipped lines count) and
MESSAGE is parse_log_line's error, for example "bad.log:3: bad source". The hidden tests include two
logs of about 1,600 lines each.""",
     [ex("$DIR/index.txt", expected=["cache entries=1 warning=0 critical=0 first=15 last=15",
                                     "db entries=3 warning=1 critical=0 first=7 last=30",
                                     "web entries=3 warning=1 critical=1 first=10 last=20",
                                     "TOTAL entries=7 files=2"]),
      ex("0042 WARNING db-1: lock: held", call="parse_log_line",
         expected={"time": 42, "level": "Warning", "source": "db-1", "message": "lock: held"}),
      ex("$DIR/bad-index.txt", expected=Err("bad.log:3: bad source")),
      ex("$DIR/missing-index.txt"), ex("$DIR/nothere.txt"), ex("$DIR/empty.txt"), ex("$DIR/blank-index.txt"),
      ex("$DIR/big-index.txt"),
      ex("12 INFO web: ", call="parse_log_line"), ex("12", call="parse_log_line"),
      ex("12x INFO a: b", call="parse_log_line"), ex(" INFO a: b", call="parse_log_line"),
      ex("1234567890 INFO a: b", call="parse_log_line"), ex("5 INFO", call="parse_log_line"),
      ex("5 NOTICE a: b", call="parse_log_line"), ex("5  INFO a: b", call="parse_log_line"),
      ex("5 DEBUG a:b", call="parse_log_line"), ex("5 DEBUG : b", call="parse_log_line"),
      ex("5 CRITICAL a_b: c", call="parse_log_line"), ex("5 CRITICAL x9-z:  two  spaces ", call="parse_log_line"),
      ex("5 info a: b", call="parse_log_line"), ex("999999999 DEBUG z: ", call="parse_log_line")],
     tier=2,
     types=["enum Lvl {\n    Debug,\n    Info,\n    Warning,\n    Critical,\n}",
            "type LogEntry {\n    time: Int\n    level: Lvl\n    source: Str\n    message: Str\n}"],
     also=["fn parse_log_line(line: Str) -> Result<LogEntry, Str>"],
     files=LOG_FILES, shown_files=["index.txt", "app.log", "db.log"],
     tags=["effects", "file", "parsing", "records", "enums", "pure-core"]),

# ======================================================================== 158
task("158-feature-flags", "Feature flags from the environment", "hard",
     "fn enabled_flags(flags: List<Str>, user: Str, groups: List<Str>) -> Result<List<Str>, Str> uses Env",
     """Write two functions.

eval_rule(flag, rule, user, groups) decides whether the feature flag named flag is on for a user who
belongs to the given groups. A rule is one or more clauses separated by ";" and holds when every
clause holds. Nothing is trimmed (a space is an ordinary character). A clause may start with one "!",
which negates the rest of the clause; the rest is then one of:
- "on" (always holds) or "off" (never holds);
- "users:NAMES": holds when user is one of NAMES, a list of names separated by "|";
- "groups:NAMES": holds when at least one of groups is one of NAMES;
- "percent:N": N is 1 to 3 ASCII digits with a value from 0 to 100; holds when bucket < N, where
bucket is computed from the text flag + ":" + user (all ASCII): start with h = 0, and for each
character set h = (h * 31 + its code) % 1000003; then bucket = h % 100. So "percent:0" never holds
and "percent:100" always does.

Every clause is checked for errors, left to right, even after a clause that does not hold, and the
first error is returned: a clause that is empty, or just "!", gives <<errv:empty clause>>; "users:"
or "groups:" with an empty name in NAMES (for example "users:", "users:a||b" or "groups:a|") gives
<<errv:empty name in users>> or <<errv:empty name in groups>>; "percent:N" with N not as described gives
<<errv:bad percent N>>; any other clause gives <<errv:unknown clause C>>, where C is the clause without
its leading "!" (so "!!on" gives "unknown clause !on", and "users" without a colon is unknown).
Otherwise return <<ok:true>> or <<ok:false>>.

enabled_flags(flags, user, groups) reads the rule of each flag from the environment variable named
"DRICSBENCH_FLAG_" followed by the flag name in uppercase (flag names are lowercase ASCII letters,
digits and `_`, so "dark_mode" reads DRICSBENCH_FLAG_DARK_MODE). A flag whose variable is not set is
off. It returns the names of the flags that are on, in the order of flags, each name once (a name
given again is skipped). The first flag, in list order, whose rule has an error gives
<<errv:FLAG: MESSAGE>>, for example "broken: bad percent 150". eval_rule must be pure, and tested
alone; only enabled_flags reads the environment. The hidden tests include rules with 3,000 names and
users in 3,000 groups.""",
     [ex(["dark_mode", "beta", "admin_panel", "legacy"], "alice", ["beta"], expected=["dark_mode", "beta"]),
      ex("new_checkout", "percent:60;!users:mallory", "root", [], call="eval_rule", expected=True),
      ex(["beta", "broken", "odd"], "x", [], expected=Err("broken: bad percent 150")),
      ex(["dark_mode", "nothing_here", "dark_mode", "admin_panel"], "alice", ["staff", "x"]),
      ex(["new_checkout", "admin_panel"], "mallory", ["staff"]), ex(["new_checkout"], "carol", []),
      ex(["odd", "broken"], "x", []), ex([], "x", []), ex("f", "off;percent:x", "u", [], call="eval_rule"), ex("f", "", "u", [], call="eval_rule"),
      ex("f", "on;", "u", [], call="eval_rule"), ex("f", "!!on", "u", [], call="eval_rule"), ex("f", "users", "u", [], call="eval_rule"),
      ex("f", "users:a||b", "a", [], call="eval_rule"), ex("f", "groups:a|", "a", ["a"], call="eval_rule"),
      ex("f", "percent:101", "a", [], call="eval_rule"),
      ex("f", "percent:0100", "a", [], call="eval_rule"), ex("f", "!percent:7;!off", "zed", [], call="eval_rule"),
      ex("f", "on:x", "a", [], call="eval_rule"),
      ex("f", "percent:-5", "a", [], call="eval_rule"), ex("f", "users:a; on", "a", [], call="eval_rule"),
      ex("rollout", "percent:42", "alice", [], call="eval_rule"),
      ex("rollout", "percent:43", "alice", [], call="eval_rule"),
      ex("big", "users:" + "|".join(f"u{i}" for i in range(3000)) + ";groups:" + "|".join(f"g{i}" for i in range(0, 6000, 2)),
         "u2999", [f"g{i}" for i in range(1, 6001, 2)] + ["g5998"], call="eval_rule"),
      ex("big", "!groups:" + "|".join(f"g{i}" for i in range(0, 6000, 2)), "u", [f"g{i}" for i in range(1, 6001, 2)],
         call="eval_rule")],
     tier=2,
     also=["fn eval_rule(flag: Str, rule: Str, user: Str, groups: List<Str>) -> Result<Bool, Str>"],
     env=FLAG_ENV,
     tags=["effects", "env", "parsing", "pure-core"]),

# ======================================================================== 159
task("159-rate-limiter", "Sliding-window rate limiter", "hard",
     "fn rate_limit(times: List<Int>, limit: Int, window: Int) -> Result<List<Bool>, Str>",
     """Write two functions for a sliding-window rate limiter: at most `limit` requests are allowed in any
window of `window` milliseconds.

rate_limit(times, limit, window) decides each request of a stream, where times[i] is the time in
milliseconds of request i. Request i is allowed when fewer than limit of the requests already
allowed (rejected ones do not count) have a time u with times[i] - window < u <= times[i]. It
returns one <<true>> (allowed) or <<false>> (rejected) per request, in order; no requests give an
empty list. Times may be negative and may repeat, but must never decrease: if times[i] < times[i - 1]
for some i, return <<errv:time goes backwards at index I>> for the smallest such i (0-based).
<<requires:limit >= 1 and window >= 1>>

check_quota(history, limit, window) asks whether a request made now may go ahead. It reads the
current time once with the clock (milliseconds since 1970). history holds the times of requests
already allowed. Errors: history decreasing anywhere gives <<errv:history not sorted at index I>>
(the smallest such i, as above); otherwise a history time later than now gives <<errv:history in the
future>>. Otherwise the request is allowed (<<ok:true>>) when fewer than limit history times u have
now - window < u <= now. check_quota must also check limit >= 1 and window >= 1 the same way, and
must read the clock and nothing else; rate_limit must be pure.

The hidden tests include 20,000 requests with a limit of 5,000, so do not rescan the window for
every request.""",
     [ex([0, 100, 200, 250, 900, 1000, 1100], 3, 1000,
         expected=[True, True, True, False, False, True, True]),
      ex([5, 5, 5, 5], 2, 1, expected=[True, True, False, False]),
      ex([10, 20, 15], 1, 10, expected=Err("time goes backwards at index 2")),
      ex([], 1, 1, expected=[]), ex([-50, -10, 0, 30], 2, 50), ex([1, 2, 3], 5, 1000),
      ex([0, 10, 10, 20, 30, 40], 1, 10), ex([3, 2, 1], 1, 1), ex([1, 2], 0, 10, fails=True),
      ex([1, 2], 1, 0, fails=True),
      ex([i * 3 // 2 for i in range(20000)], 5000, 10000),
      ex([(i // 7) * 13 for i in range(20000)], 40, 300),
      ex([0, 10, 20], 1, 1000, call="check_quota", expected=True),
      ex([0, 10, 20], 3, 4000000000000, call="check_quota", expected=False),
      ex([0, 10, 20], 4, 4000000000000, call="check_quota"),
      ex([5, 4000000000000], 1, 10, call="check_quota"), ex([10, 5, 4000000000000], 1, 10, call="check_quota"),
      ex([], 1, 1, call="check_quota"), ex([1], 0, 1, call="check_quota", fails=True)],
     tier=2, contracts=["requires"],
     also=[{"sig": "fn check_quota(history: List<Int>, limit: Int, window: Int) -> Result<Bool, Str> uses Clock",
            "contracts": ["requires"]}],
     tags=["effects", "clock", "sliding-window", "contracts", "pure-core"]),

# ======================================================================== 160
task("160-pipeline-stages", "Run items through pipeline stages", "hard",
     "fn run_stages(items: List<Str>, stage_count: Int, stage: Fn(Int, Str) -> Result<Str, Str> uses e, max_failures: Int) -> Result<List<Str>, Str> uses e",
     """Run every item through a pipeline of stage_count stages, numbered from 0. stage(k, value) runs
stage k on a value and returns the new value, or an error message. The pipeline runs stage by stage:
first stage 0 on every item, in item order, then stage 1 on every item that has not failed, in item
order, and so on. An item whose stage returns an error has failed: it records the stage number and
the message, and no later stage is run on it. Call stage exactly once per (stage, live item) pair in
this order, and never otherwise.

Count the failures as they happen: when the failure just recorded is number max_failures, stop at
once and return <<errv:aborted at stage K on item I: MESSAGE>>, where I is the 0-based position of
the item in items. Otherwise return one line per item, in item order: "ok VALUE" with the item's
final value, or "failed at stage K: MESSAGE". With stage_count 0 every item gives "ok ITEM"; no
items give an empty list.

stage may have effects: `uses e` in the signature is an effect variable, so run_stages has exactly the
effects of the stage it is given and is pure when stage is pure; a hidden test passes a stage that
reads an environment variable.
<<requires:stage_count >= 0 and max_failures >= 1>> The hidden tests include 2,000 items through 6
stages.""",
     [ex(["tea", "", "jam"], 2, ST_UPPER, 5, expected=["ok TEA!", "failed at stage 0: empty", "ok JAM!"]),
      ex(["7", "x", "60", "12"], 3, ST_NUM, 10,
         expected=["ok 14", "failed at stage 0: not a number: x", "failed at stage 2: too big: 120", "ok 24"]),
      ex(["7", "x", "60", "12"], 3, ST_NUM, 2, expected=Err("aborted at stage 2 on item 2: too big: 120")),
      ex([], 3, ST_UPPER, 1), ex(["a", "", "b"], 0, ST_UPPER, 1), ex(["", "b", ""], 1, ST_UPPER, 2),
      ex(["x2", "x0", "x1", "ok"], 4, ST_TAG, 2), ex(["x2", "x0", "x1", "ok"], 4, ST_TAG, 3),
      ex(["x2", "x0", "x1", "ok"], 4, ST_TAG, 4),
      ex(["a", "bad", "c"], 2, ST_ENV, 9, uses=["Env"]),
      ex(["bad"], 1, ST_ENV, 1, uses=["Env"]),
      ex(["a"], 2, ST_ID, 0, fails=True), ex(["a"], -1, ST_ID, 1, fails=True),
      ex([str(i % 37) if i % 41 else "q" for i in range(2000)], 6, ST_NUM, 2000),
      ex([f"x{i % 9}y{i}" for i in range(2000)], 6, ST_TAG, 1000),
      ex([f"x{i % 9}y{i}" for i in range(2000)], 6, ST_TAG, 1200)],
     tier=2, contracts=["requires"], env={"DRICSBENCH_STAGE_SUFFIX": "-v2"},
     tags=["closures", "effect-variable", "result", "contracts"]),

# ======================================================================== 161
task("161-generic-heap", "Running medians with a generic heap", "hard",
     "fn running_medians_int(xs: List<Int>) -> List<Int>",
     """Write two functions that return the running lower medians of a list: item i of the result is the
lower median of xs[0..=i], the first i + 1 items. The lower median of k items is the item at 0-based
index (k - 1) / 2 (rounded down) when the k items are sorted in ascending order; so for [5, 1, 3]
the result is [5, 1, 3], and for [2, 4] it is [2, 2]. An empty list gives an empty list.
running_medians_int(xs) works on integers (which may be negative and may repeat), and
running_medians_str(xs) on texts, ordered by code point ("B" < "a" < "ab" < "b").

Implement the binary heaps yourself, once, as generic code shared by both functions (for example a
heap stored in a list, with generic push and pop functions over any ordered item type and a comparison
that selects a min-heap or a max-heap), rather than writing the same algorithm twice. The hidden tests
include 20,000 integers and 8,000 texts: sorting the prefix again for every item is too slow, and a
heap gives each new median in logarithmic time.""",
     [ex([5, 1, 3, 2, 8], expected=[5, 1, 3, 2, 3]),
      ex(["pear", "apple", "fig", "Kiwi"], call="running_medians_str", expected=["pear", "apple", "fig", "apple"]),
      ex([], expected=[]),
      ex([2, 4]), ex([7, 7, 7, 1, 1]), ex([-3, -1, -2, -5, 0, 10]), ex(list(range(30, 0, -1))),
      ex([(i * 7919) % 20011 - 10000 for i in range(20000)]),
      ex([i // 3 for i in range(20000)]),
      ex([], call="running_medians_str"), ex(["b", "a", "B", "ab", "", "a"], call="running_medians_str"),
      ex(["é", "e", "z", "ä"], call="running_medians_str"),
      ex([f"w{(i * 6007) % 8009:05d}" for i in range(8000)], call="running_medians_str")],
     tier=2,
     also=["fn running_medians_str(xs: List<Str>) -> List<Str>"],
     tags=["heap", "generics", "algorithms"]),

# ======================================================================== 162
task("162-generic-collections", "Group, total and rank with closures", "hard",
     "fn sales_report(sales: List<Sale>, key: Fn(Sale) -> Str, amount: Fn(Sale) -> Int, n: Int) -> List<Str>",
     """<<types>>Write three functions; key and amount are pure functions supplied by the caller.

group_totals(sales, key, amount) groups the sales by key(sale) and returns a map from each key to the
sum of amount(sale) over its group. Only keys that occur are in the map; no sales give an empty map.

top_n(totals, n) ranks the entries of a map: larger totals first, and equal totals by key in code-point
order. It returns the first n entries (all of them if there are fewer) as "KEY=TOTAL", for example
"north=22". <<requires:n >= 0>>

sales_report(sales, key, amount, n) returns top_n(group_totals(sales, key, amount), n), then, if some
groups were left out, the line "others=SUM groups=K" with the sum of their totals and their number,
then always the line "total=SUM" with the sum over all groups. Totals may be negative or zero; a
group whose total is zero is still a group. sales_report must check n >= 0 the same way (the
hidden tests call it with a negative n). The hidden tests include 5,000 sales.""",
     [ex(SALES, K_REGION, A_REVENUE, 2, expected=["north=28", "east=20", "others=14 groups=1", "total=62"]),
      ex(SALES, K_PRODUCT, A_UNITS, 5, expected=["tea=8", "cake=3", "total=11"]),
      ex(SALES, K_REGION, A_UNITS, call="group_totals", expected={"north": 4, "south": 2, "east": 5}),
      ex({"b": 3, "a": 3, "c": 9, "d": -1}, 3, call="top_n", expected=["c=9", "a=3", "b=3"]),
      ex([], K_REGION, A_UNITS, 3), ex([], K_REGION, A_UNITS, call="group_totals"),
      ex(SALES, K_BOTH, A_REVENUE, 0), ex(SALES, K_REGION, A_REFUND, 1), ex(SALES, K_BOTH, A_REFUND, 10),
      ex({}, 2, call="top_n"), ex({"x": 0, "y": 0, "Y": 0}, 2, call="top_n"), ex({"a": 1}, -1, call="top_n", fails=True),
      ex(SALES, K_REGION, A_UNITS, -2, fails=True),
      ex(big_sales(5000), K_BOTH, A_REVENUE, 12), ex(big_sales(5000), K_PRODUCT, A_UNITS, 40),
      ex(big_sales(5000), K_REGION, A_REFUND, call="group_totals")],
     tier=2, contracts=["requires"],
     types=["type Sale {\n    region: Str\n    product: Str\n    units: Int\n    price: Int\n}"],
     also=["fn group_totals(sales: List<Sale>, key: Fn(Sale) -> Str, amount: Fn(Sale) -> Int) -> Map<Str, Int>",
           {"sig": "fn top_n(totals: Map<Str, Int>, n: Int) -> List<Str>", "contracts": ["requires"]}],
     tags=["closures", "maps", "sorting", "records", "contracts"]),

# ======================================================================== 163
task("163-retry-with-backoff", "Retry with exponential backoff", "hard",
     "fn retry_calls(call: Fn(Int) -> Result<Str, Str> uses e, policy: Policy) -> Result<List<Str>, Str> uses e",
     """<<types>>Call an unreliable operation with retries and return the log. call(k) makes attempt
number k (counting from 1) and returns a value or an error message. Make attempts k = 1, 2, ... in
order, calling call exactly once per attempt and never after the outcome below is decided:
- If attempt k succeeds with V, add "attempt K: ok V" and then "waited W ms" to the log, where W is
the total delay so far, and return <<ok:the log>>.
- If it fails with a message M that starts with "fatal:", return <<errv:fatal at attempt K: M>>.
- If it fails and k is policy.max_attempts, return <<errv:gave up after K attempts: M>>.
- Otherwise the delay before the next attempt is D = min(policy.max_delay, policy.base_delay * 2^(k - 1))
(so base_delay, then twice that, and so on, capped at max_delay; once the cap is reached it stays
there, and nothing may overflow even after thousands of attempts). If the total delay so far plus D
is more than policy.budget, return <<errv:budget exceeded at attempt K: M>>. Otherwise add
"attempt K: failed M, retry in D ms" to the log, add D to the total delay, and continue.

`call` may have effects: `uses e` is an effect variable, so retry_calls has exactly the effects of the
call it is given; a hidden test passes a call that reads an environment variable. <<requires:policy.max_attempts >= 1, and base_delay, max_delay and budget are
all >= 0>> The hidden tests include 3,000 attempts.""",
     [ex(att_ge(3), pol(5, 100, 1000, 10000),
         expected=["attempt 1: failed timeout, retry in 100 ms", "attempt 2: failed timeout, retry in 200 ms",
                   "attempt 3: ok v3", "waited 300 ms"]),
      ex(ATT_FATAL, pol(5, 10, 1000, 10000), expected=Err("fatal at attempt 3: fatal: disk full")),
      ex(att_ge(9), pol(4, 1, 8, 100), expected=Err("gave up after 4 attempts: timeout")),
      ex(att_ge(1), pol(1, 5, 5, 0)), ex(att_ge(6), pol(10, 100, 250, 10000)),
      ex(att_ge(6), pol(10, 100, 250, 900)), ex(att_ge(6), pol(10, 100, 250, 950)), ex(att_ge(3), pol(9, 0, 0, 0)),
      ex(att_ge(2), pol(2, 7, 1, 1)), ex(att_ge(5, "fatal"), pol(9, 1, 1, 100)),
      ex(att_ge(5, "fatal:x"), pol(9, 1, 1, 100)),
      ex(ATT_ENV, pol(5, 3, 100, 100), uses=["Env"]), ex(ATT_ENV, pol(2, 3, 100, 100), uses=["Env"]),
      ex(att_ge(1), pol(0, 1, 1, 1), fails=True), ex(att_ge(1), pol(3, -1, 1, 1), fails=True),
      ex(att_ge(2999), pol(3000, 1, 64, 1000000)), ex(att_ge(4000), pol(3000, 3, 1 << 40, 1 << 52)),
      ex(att_ge(2000), pol(3000, 5, 4096, 400000))],
     tier=2, contracts=["requires"], env={"DRICSBENCH_RETRY_AFTER": "4"},
     types=["type Policy {\n    max_attempts: Int\n    base_delay: Int\n    max_delay: Int\n    budget: Int\n}"],
     tags=["closures", "effect-variable", "result", "records", "contracts"]),

# ======================================================================== 164
task("164-kv-store-file", "Replay a key-value command file to a snapshot", "hard",
     "fn replay(commands_path: Str, snapshot_path: Str) -> Result<Str, Str> uses File",
     """Write two functions for a small key-value store with nested transactions.

apply_commands(lines) runs the commands in lines, numbered from 1, against a store that starts empty,
and returns the final store as a map from key to value. A line that is empty or starts with "#" is
skipped. A KEY is one or more characters other than space. The commands are, exactly:
- "set KEY VALUE": VALUE is everything after the space that follows KEY (it may contain spaces and may
be empty, as in "set k "); "set KEY" with no second space is a bad command.
- "del KEY": removes KEY (a missing key is fine).
- "incr KEY N": N is an optional "-" followed by 1 to 12 ASCII digits. A missing KEY counts as 0;
otherwise its value must be an integer in the same form, else <<errv:line L: not an integer: KEY>>.
The new value is the sum written in decimal with no leading zeros ("-3", "0", "15").
- "begin" starts a transaction (transactions nest); "commit" ends the innermost one, keeping its
changes; "rollback" ends it, undoing every change made since its "begin" (including those of
transactions committed inside it). "commit" or "rollback" with no open transaction gives
<<errv:line L: no transaction>>.
Any other line, or a command with missing or extra parts, gives <<errv:line L: bad command>>. A
transaction still open after the last line gives <<errv:unclosed transaction>>. The first error stops
everything.

replay(commands_path, snapshot_path) reads the file at commands_path, splits it on "\\n" (a final
"\\n" does not add a line; lines are not trimmed) and runs apply_commands on the lines. It then writes
the snapshot file at snapshot_path: one line "KEY=VALUE\\n" per key, in code-point order of KEY (an
empty store gives an empty file), then reads the snapshot file back and returns <<ok:its content>>.
Errors: <<errv:cannot read PATH>> for the commands file or the snapshot read-back, <<errv:cannot write
PATH>> if the snapshot cannot be written (PATH as given), and apply_commands' errors unchanged.
apply_commands must be pure and is tested alone. The hidden tests include 3,000 commands.""",
     [ex("$DIR/cmds.txt", "$DIR/snap1.txt", expected="name=Ada Lovelace\nvisits=5\n"),
      ex(["set a 1", "begin", "set a 2", "begin", "del a", "rollback", "incr a 5", "commit", "begin", "set b x",
          "rollback"], call="apply_commands", expected={"a": "7"}),
      ex("$DIR/bad.txt", "$DIR/snap2.txt", expected=Err("line 4: not an integer: a")),
      ex("$DIR/tx.txt", "$DIR/snap3.txt"), ex("$DIR/open.txt", "$DIR/snap4.txt"), ex("$DIR/empty.txt", "$DIR/snap5.txt"),
      ex("$DIR/none.txt", "$DIR/snap6.txt"), ex("$DIR/cmds.txt", "$DIR/no/such/dir/snap.txt"),
      ex("$DIR/big.txt", "$DIR/snap7.txt"),
      ex(["set k ", "set  x", "x"], call="apply_commands"), ex(["set k  two  spaces "], call="apply_commands"), ex(["del"], call="apply_commands"),
      ex(["begin x"], call="apply_commands"),
      ex(["commit"], call="apply_commands"), ex(["begin", "commit", "rollback"], call="apply_commands"),
      ex(["incr n -007", "incr n 2", "incr m 0", "incr z -0"], call="apply_commands"),
      ex(["set n 007", "incr n 1"], call="apply_commands"), ex(["set n +7", "incr n 1"], call="apply_commands"),
      ex(["incr n 1234567890123"], call="apply_commands"), ex(["incr n"], call="apply_commands"),
      ex(["incr n --1"], call="apply_commands"),
      ex(["# set a 1", "", " set a 1"], call="apply_commands"), ex([], call="apply_commands"),
      ex(["begin", "begin", "set q 1", "commit", "set r 2"], call="apply_commands"),
      ex(["SET a 1"], call="apply_commands")],
     tier=2,
     also=["fn apply_commands(lines: List<Str>) -> Result<Map<Str, Str>, Str>"],
     files=KV_FILES, shown_files=["cmds.txt", "bad.txt"],
     tags=["effects", "file", "transactions", "maps", "pure-core"]),

# ======================================================================== 165
task("165-package-resolver", "Resolve package versions", "hard",
     "fn resolve(releases: List<Release>, root: List<Str>) -> Result<List<Str>, Str>",
     """<<types>>Write two functions for a tiny package manager.

A version is "A.B.C": three parts separated by ".", each 1 to 6 ASCII digits (leading zeros allowed,
"1.02.0" equals "1.2.0"). Versions compare part by part as numbers, so 1.10.0 > 1.9.9.

satisfies(version, constraint) tells whether version meets constraint. A constraint is "*" (any
version) or one or more comparators separated by "," (no spaces), all of which must hold. A
comparator is an operator followed by a version: ">=", "<=", ">", "<" and "=" compare as usual, and
"^A.B.C" means at least A.B.C and below (A+1).0.0 when A > 0, below 0.(B+1).0 when A = 0 and B > 0,
and below 0.0.(C+1) when A = B = 0. Errors: a bad version argument gives <<errv:bad version V>>
(checked first); then each comparator, left to right: one that does not start with an operator gives
<<errv:bad constraint CONSTRAINT>> (the whole constraint text; an empty comparator is bad too), and an
operator followed by a bad version gives <<errv:bad version V>> (that comparator's version text). Every
comparator is checked even after one that does not hold.

resolve(releases, root) picks one release for each package needed. A requirement is "NAME CONSTRAINT"
(exactly one space; NAME non-empty); a release's deps are its requirements. Keep a queue of
(requirement, requirer) pairs, starting with root's requirements in order, each with requirer "root".
Repeatedly take the first pair from the queue:
- a requirement that is not as described gives <<errv:bad requirement R>>;
- if NAME is already chosen, the chosen version must satisfy the constraint, else return
<<errv:conflict: NAME@V chosen by A does not satisfy CONSTRAINT from B>>, where A is the requirer that
caused the choice and B this requirer;
- otherwise, no release named NAME gives <<errv:unknown package NAME from B>>; else choose the highest
version among the releases named NAME that satisfies the constraint (none gives
<<errv:no version of NAME satisfies CONSTRAINT from B>>), and add that release's deps to the end of
the queue, in order, each with requirer "NAME@V".
Constraint errors from satisfies are returned unchanged, and the first error stops everything. The V
in messages and results is the version as written in the release. When the queue is empty, return
the chosen releases as "NAME@V", sorted by NAME in code-point order. Release versions are valid,
and no two releases have the same name and an equal version. The hidden tests include 1,200
releases.""",
     [ex(RELEASES, ["app *"], expected=["app@1.0.0", "json@0.10.2", "log@1.10.0", "web@2.3.1"]),
      ex("1.10.0", ">=1.2.0,<2.0.0", call="satisfies", expected=True),
      ex(RELEASES, ["log <1.2.0", "app *"],
         expected=Err("conflict: log@1.0.0 chosen by root does not satisfy ^1.2.0 from web@2.3.1")),
      ex(RELEASES, []), ex(RELEASES, ["web =2.0.0", "app =1.0.0"]),
      ex(RELEASES, ["web ^3.1.0"]), ex(RELEASES, ["db *"]), ex(RELEASES, ["web  *"]),
      ex(RELEASES, ["log ~1.0.0"]), ex(RELEASES, ["log >=1.x.0"]),
      ex([rel("a", "1.0.0", ["b ^1.0.0"]), rel("b", "1.5.0", ["a >1.0.0"])], ["a *"]),
      ex([rel("a", "1.0.0", ["b ^1.0.0"]), rel("b", "1.5.0", ["a >=1.0.0", "c *"])], ["a *"]),
      ex([rel("a", "01.2.0"), rel("a", "1.10.0"), rel("a", "1.9.0")], ["a <1.10.0"]),
      ex("0.3.0", "^0.2.1", call="satisfies"),
      ex("0.0.3", "^0.0.3", call="satisfies"), ex("2.0.0", "^1.9.9", call="satisfies"), ex("1.2", "*", call="satisfies"), ex("1.2.3.4", ">1.0.0", call="satisfies"),
      ex("1.2.3", ">1.0.0,", call="satisfies"), ex("1.2.3", "<1.0.0,=x", call="satisfies"),
      ex("1.2.3", "<=1.2.3,>=1.2.3,=1.2.3", call="satisfies"),
      ex("1234567.0.0", "*", call="satisfies"),
      ex("10.0.0", "", call="satisfies"),
      ex(big_releases(300), ["p000 *"]), ex(big_releases(300), ["p299 <1.1.0", "p000 *"])],
     tier=2,
     types=["type Release {\n    name: Str\n    version: Str\n    deps: List<Str>\n}"],
     also=["fn satisfies(version: Str, constraint: Str) -> Result<Bool, Str>"],
     tags=["parsing", "records", "graphs", "result"]),

# ======================================================================== 166
task("166-monte-carlo-seeded", "Seeded gambler's ruin simulation", "hard",
     "fn simulate_ruin(seed: Int, trials: Int, g: Game) -> RuinStats",
     """<<types>>Write two functions for a reproducible Monte Carlo simulation.

minstd_next(state) is one step of the MINSTD generator: it returns state * 48271 % 2147483647.
minstd_next: <<requires:1 <= state < 2147483647>>

simulate_ruin(seed, trials, g) plays `trials` games of gambler's ruin with one generator whose state
starts at seed. Each game starts with g.start coins and 0 rounds played. While the coins are above 0
and below g.target and fewer than g.max_rounds rounds have been played in this game, play a round:
advance the state with minstd_next, draw r = state % 100, win a coin if r < g.win_percent and lose
one otherwise. A game that ends with g.target coins is a win, one that ends with 0 coins a loss, and
any other (it ran out of rounds) is unfinished. The generator continues from game to game. Return
the number of wins, losses and unfinished games, the total number of rounds over all games, and the
final generator state (seed if no round was played).
simulate_ruin: <<requires:1 <= seed < 2147483647, trials >= 0, 0 < g.start < g.target,
0 <= g.win_percent <= 100 and g.max_rounds >= 0>> Every product stays below 2^47. The hidden tests
include about 50,000 rounds.""",
     [ex(1, 3, {"start": 2, "target": 4, "win_percent": 50, "max_rounds": 100},
         expected={"wins": 2, "losses": 1, "unfinished": 0, "rounds": 16, "final_state": 1098894339}),
      ex(1, call="minstd_next", expected=48271),
      ex(42, 2, {"start": 1, "target": 2, "win_percent": 0, "max_rounds": 5},
         expected={"wins": 0, "losses": 2, "unfinished": 0, "rounds": 2, "final_state": 1226992407}),
      ex(48271, call="minstd_next"), ex(2147483646, call="minstd_next"), ex(0, call="minstd_next", fails=True),
      ex(2147483647, call="minstd_next", fails=True),
      ex(7, 0, game(3, 6, 50, 10)), ex(7, 5, game(3, 6, 50, 0)), ex(7, 4, game(1, 3, 100, 10)),
      ex(123456, 50, game(5, 10, 50, 8)), ex(99, 20, game(10, 12, 45, 1000)),
      ex(2147483646, 10, game(2, 5, 60, 30)),
      ex(20260101, 200, game(15, 30, 50, 2000)), ex(5, 400, game(3, 8, 49, 500)),
      ex(0, 1, game(1, 2, 50, 5), fails=True), ex(1, -1, game(1, 2, 50, 5), fails=True),
      ex(1, 1, game(2, 2, 50, 5), fails=True), ex(1, 1, game(1, 2, 101, 5), fails=True)],
     tier=2, contracts=["requires"],
     types=["type Game {\n    start: Int\n    target: Int\n    win_percent: Int\n    max_rounds: Int\n}",
            "type RuinStats {\n    wins: Int\n    losses: Int\n    unfinished: Int\n    rounds: Int\n    final_state: Int\n}"],
     also=[{"sig": "fn minstd_next(state: Int) -> Int", "contracts": ["requires"]}],
     tags=["simulation", "records", "contracts", "random-seeded"]),

# ======================================================================== 167
task("167-parse-http-request", "Parse an HTTP request", "hard",
     "fn parse_request(text: Str) -> Result<Request, Str>",
     """<<types>>Write two functions. The input is ASCII.

parse_query(query) parses a query string such as "q=tea+cake&page=2". Split it on "&"; skip empty
pieces; split each piece at its first "=" into key and value (a piece without "=" has the value "").
In both key and value, "+" means a space and "%XY" (X and Y hexadecimal digits, either case) means the
character with that code, which must be from 32 to 126; any other "%" gives <<errv:bad escape in
query>>. A key that is empty after decoding gives <<errv:empty key in query>>. A key given again
replaces the earlier value. Pieces are processed left to right and the first error is returned.

parse_request(text) parses an HTTP/1.x request. The head ends at the first "\\r\\n\\r\\n"; if there is
none, return <<errv:incomplete headers>>. The head's lines are separated by "\\r\\n"; the body is
everything after the "\\r\\n\\r\\n". Check, in this order, and return the first error:
1. the first line must be exactly three non-empty parts separated by single spaces, METHOD TARGET
VERSION, else <<errv:bad request line>>;
2. METHOD must be one or more uppercase ASCII letters, else <<errv:bad method>>;
3. TARGET must start with "/", else <<errv:bad target>>; path is TARGET up to its first "?" (all of it
if none), and the text after that "?" is parsed with parse_query (no "?" gives an empty map; its
errors are returned unchanged);
4. VERSION must be "HTTP/1.0" or "HTTP/1.1", else <<errv:bad version>>;
5. each later line is a header "NAME:VALUE": NAME is the text before the first ":", must be non-empty
and made of ASCII letters, digits and "-", else <<errv:bad header at line N>> (N counts the request
line as line 1); the header's key is NAME in lowercase, and its value is the text after the ":" with
spaces and tabs trimmed from both ends. A header given again gets the values joined with ", " in order;
6. an HTTP/1.1 request without a "host" header gives <<errv:missing host>>;
7. if there is a "content-length" header, its value must be 1 to 9 ASCII digits, else <<errv:bad
content-length>>, and the body must have exactly that many characters, else <<errv:body too short>>
or <<errv:body too long>>; without it, a non-empty body gives <<errv:body without content-length>>.
Return the method, path, query, version, headers and body, where query holds the entries of the
query map and headers the headers (key and value), each list as Pair records sorted by name in
code-point order. The hidden tests include a
request with 2,000 headers.""",
     [ex(req("GET /search?q=green+tea&page=2 HTTP/1.1", "Host: shop.example", "Accept: text/html"),
         expected={"method": "GET", "path": "/search",
                   "query": [{"name": "page", "value": "2"}, {"name": "q", "value": "green tea"}], "version": "HTTP/1.1",
                   "headers": [{"name": "accept", "value": "text/html"}, {"name": "host", "value": "shop.example"}],
                   "body": ""}),
      ex("a=1&&b=%41%7e&a=3&flag", call="parse_query", expected={"a": "3", "b": "A~", "flag": ""}),
      ex(req("POST /items HTTP/1.0", "Content-Length: 5", body="abc"), expected=Err("body too short")),
      ex(req("POST /items HTTP/1.0", "Content-Length:  3 ", "X-Tag: a", "x-tag:b", body="abc")),
      ex(req("PUT /x?k=%2 HTTP/1.1", "Host: h")), ex(req("GET  /x HTTP/1.1", "Host: h")),
      ex(req("GET x HTTP/1.1", "Host: h")), ex(req("GET /x HTTP/2.0", "Host: h")),
      ex(req("GET /x HTTP/1.1", "Host: h", "Bad Header: 1")), ex(req("GET /x HTTP/1.1", ": nothing")),
      ex(req("GET /x?=1 HTTP/1.0")),
      ex("GET /x HTTP/1.1\r\nHost: h\r\n"), ex(req("GET /x HTTP/1.0", body="hello")),
      ex(req("GET /x HTTP/1.0", "Content-Length: 2", body="hello")),
      ex(req("GET /x HTTP/1.0", "Content-Length: -2")), ex(req("GET /x? HTTP/1.0", "Empty:", "Multi: a:b:c", "Tabs:\t v \t")),
      ex(req("DELETE /a/b?x=1?y HTTP/1.1", "HOST: h", body="")),
      ex(req("POST / HTTP/1.1", "Host: h", "Content-Length: 4", body="a\r\n\r")),
      ex("", call="parse_query"), ex("%", call="parse_query"),
      ex("a=%0A", call="parse_query"), ex("%20=x", call="parse_query"),
      ex("+=%2B&x=%3d%3D", call="parse_query"), ex("=x&%zz", call="parse_query"),
      ex(req("GET /big HTTP/1.1", *[f"X-H{i % 700}: v{i}" for i in range(2000)], "Host: h"))],
     tier=2,
     types=["type Pair {\n    name: Str\n    value: Str\n}",
            "type Request {\n    method: Str\n    path: Str\n    query: List<Pair>\n    version: Str\n    headers: List<Pair>\n    body: Str\n}"],
     also=["fn parse_query(query: Str) -> Result<Map<Str, Str>, Str>"],
     tags=["parsing", "records", "maps", "result"]),

# ======================================================================== 168
task("168-editor-undo-redo", "Text editor with undo and redo", "hard",
     "fn run_editor(commands: List<Str>) -> Result<Editor, Str>",
     """<<types>>Run editor commands on a text buffer that starts empty with the cursor at 0, and return the
final text, cursor and the sizes of the undo and redo stacks. The cursor is a position between
characters, from 0 (before the first) to the text's length (after the last). Texts are ASCII.
Commands, numbered from 1, are exactly:
- "type TEXT": TEXT is everything after "type " and must be non-empty; insert it at the cursor and
put the cursor after it.
- "left N", "right N": move the cursor N characters, stopping at 0 or at the end. "home", "end": move
it to 0 or to the end.
- "backspace N": delete the N characters before the cursor (fewer if the cursor is nearer the start);
"delete N": delete the N characters after the cursor (fewer near the end). The cursor stays at the
same place relative to the remaining text.
- "undo", "redo".
N is 1 to 6 ASCII digits (0 is allowed). Any other command gives <<errv:command K: bad command>>.

Undo history: type, backspace and delete are edits. An edit that leaves the text unchanged does
nothing at all (it is not recorded and does not clear the redo stack). An edit that changes the text
pushes the state before it (text and cursor) onto the undo stack and clears the redo stack, except
that a type command directly after another type command in the list joins that command's step: it
pushes nothing (so one undo removes the whole run of typing). "undo" with an empty undo stack does
nothing; otherwise it pushes the current state onto the redo stack and restores the state popped from
the undo stack. "redo" does the reverse. Moving the cursor is not an edit and changes neither stack.
The hidden tests include 4,000 commands.""",
     [ex(["type hello", "type  world", "left 6", "backspace 2", "undo", "undo", "redo"],
         expected={"text": "hello world", "cursor": 5, "undo_depth": 1, "redo_depth": 1}),
      ex(["type abc", "home", "delete 1", "type X", "type Y", "undo"],
         expected={"text": "bc", "cursor": 0, "undo_depth": 2, "redo_depth": 1}),
      ex(["type a", "jump 3"], expected=Err("command 2: bad command")),
      ex([]), ex(["undo", "redo", "backspace 5", "delete 3", "left 2"]), ex(["type ab", "undo", "home", "redo"]),
      ex(["type abc", "undo", "backspace 1", "redo"]), ex(["type abc", "undo", "type x", "redo"]),
      ex(["type abc", "left 1", "type X", "type Y", "undo", "undo", "redo", "redo", "redo"]),
      ex(["type abcdef", "left 3", "backspace 10", "right 1", "delete 10", "undo"]),
      ex(["type a", "type"]), ex(["type "]), ex(["left"]), ex(["left 1234567"]), ex(["left -1"]),
      ex(["type x", "left 0", "type y", "undo"]), ex(["type ab", "right 000009", "end", "home"]),
      ex(["type  spaced  out "]), ex(["type a", "Undo"]), ex(["type a", "undo 1"]),
      ex(["type a", "type b", "undo", "type c", "type d", "undo", "undo"]),
      ex(_editor_big(4000))],
     tier=2,
     types=["type Editor {\n    text: Str\n    cursor: Int\n    undo_depth: Int\n    redo_depth: Int\n}"],
     tags=["simulation", "records", "stacks", "result"]),

# ======================================================================== 169
task("169-tournament-standings", "League table with tie-breakers", "hard",
     "fn standings(results: Str) -> Result<List<Row>, Str>",
     """<<types>>Build a league table from match results. results has one match per line (lines split on
"\\n", numbered from 1); a line that is empty or only spaces is skipped. Split a line into words on
runs of spaces. Exactly one word must be a score "G1-G2" (each 1 or 2 ASCII digits); the home team's
name is the words before it joined with single spaces and the away team's the words after it, and
both must be non-empty, else <<errv:line N: bad result>> (a line with two score words is bad too).
The home team scored G1 and the away team G2. A team cannot play itself: <<errv:line N: team plays
itself>>. Team names are compared exactly.

Every team that appears gets one row: matches played, won, drawn, lost, goals scored and conceded,
and points (3 for a win, 1 for a draw, 0 for a loss). Order the rows by, in turn:
1. more points; 2. better goal difference (scored minus conceded); 3. more goals scored;
4. among a group of teams equal on 1-3: more points earned in the matches played between teams of that
group only (head-to-head); 5. team name in code-point order.
No matches give an empty list. The hidden tests include a league of 60 teams playing 3,540 matches.""",
     [ex("Lions 2-1 Tigers\nTigers 3-3 Bears\nBears 0-1 Lions\n",
         expected=[{"team": "Lions", "played": 2, "won": 2, "drawn": 0, "lost": 0, "scored": 3, "conceded": 1, "points": 6},
                   {"team": "Tigers", "played": 2, "won": 0, "drawn": 1, "lost": 1, "scored": 4, "conceded": 5, "points": 1},
                   {"team": "Bears", "played": 2, "won": 0, "drawn": 1, "lost": 1, "scored": 3, "conceded": 4, "points": 1}]),
      ex("Real  Club 1-0 Old Town\n\n  Old Town 2-2 Real Club  \n"),
      ex("Lions 2-1 Tigers\nLions 1-1\n", expected=Err("line 2: bad result")),
      ex(""), ex("A 1-0 A"), ex("A 1-0 B\nA 100-0 B"), ex("A 1-1 2-2 B"), ex("A 1:0 B"), ex("1-0 B"),
      ex("A 07-01 B\nB 1-0 C"),
      ex("A 1-0 B\nB 1-0 C\nC 1-0 A\nD 0-0 E"),
      ex("A 2-0 B\nB 1-0 C\nC 1-0 A\nA 0-1 D\nD 0-1 B\nC 2-1 D"),
      ex("X 1-0 Y\nY 2-1 Z\nZ 1-0 W\nW 2-1 X\nX 0-0 Z\nY 0-0 W"),
      ex("b 1-0 a\nB 0-1 a\nA 1-1 b"),
      ex(_league(60))],
     tier=2,
     types=["type Row {\n    team: Str\n    played: Int\n    won: Int\n    drawn: Int\n    lost: Int\n    scored: Int\n    conceded: Int\n    points: Int\n}"],
     tags=["parsing", "sorting", "records", "result"]),

# ======================================================================== 170
task("170-reconcile-statements", "Reconcile two CSV statements", "hard",
     "fn reconcile(bank_path: Str, ledger_path: Str) -> Result<Report, Str> uses File",
     """<<types>>Write three functions to reconcile a bank statement with a ledger.

parse_amount(text) parses an amount of money in cents: an optional "-", then 1 to 10 ASCII digits, a
".", and exactly 2 ASCII digits; so "12.05" is 1205 and "-0.50" is -50. Anything else gives
<<errv:bad amount TEXT>>.

format_cents(cents) is the reverse: the sign "-" for a negative amount, the whole units with no
leading zeros (at least one digit), ".", and two digits: 1205 gives "12.05", -50 gives "-0.50", 0
gives "0.00".

reconcile(bank_path, ledger_path) reads two CSV files, first the bank file and then the ledger. Each
must start with the line "id,date,amount" exactly, else <<errv:PATH:1: bad header>> (an empty file
too). Every later line, split on "\\n" and numbered from 1 (the header is line 1), is a record unless
it is empty. Check each record in this order: split on "," into exactly 3 fields, else <<errv:PATH:N:
expected 3 fields>>; the id must be non-empty, else <<errv:PATH:N: empty id>>; the date must be
"YYYY-MM-DD" with every Y, M and D an ASCII digit, else <<errv:PATH:N: bad date DATE>>; the amount must
parse with parse_amount, else <<errv:PATH:N: bad amount TEXT>>; an id already seen in the same file
gives <<errv:PATH:N: duplicate id ID>>. PATH is the path as given, and a file that cannot be read
gives <<errv:cannot read PATH>>. All of the bank file is checked before the ledger is read.

Then match the records by id. The report has: matched, the number of ids in both files with the same
date and amount; mismatched, for each id in both files that differ in date or amount, the line
"ID: bank DATE AMOUNT, ledger DATE AMOUNT" (amounts written with format_cents); only_in_bank and
only_in_ledger, the line "ID DATE AMOUNT" for each id found in only that file; and difference, the
bank's total minus the ledger's total, in cents. The three lists are sorted by id in code-point
order. parse_amount and format_cents must be pure and are tested alone. The hidden tests include
files of about 2,500 records.""",
     [ex("$DIR/bank.csv", "$DIR/ledger.csv",
         expected={"matched": 1, "mismatched": ["t1: bank 2026-01-02 12.50, ledger 2026-01-02 12.05",
                                                "t2: bank 2026-01-03 -4.00, ledger 2026-01-04 -4.00"],
                   "only_in_bank": ["t5 2026-01-09 0.99"], "only_in_ledger": ["t4 2026-01-07 7.25"], "difference": -581}),
      ex("-0.50", call="parse_amount", expected=-50),
      ex("$DIR/bank.csv", "$DIR/dup.csv", expected=Err("$DIR/dup.csv:4: duplicate id a")),
      ex("$DIR/same.csv", "$DIR/same.csv"), ex("$DIR/headonly.csv", "$DIR/bank.csv"),
      ex("$DIR/badhead.csv", "$DIR/nope.csv"), ex("$DIR/bank.csv", "$DIR/nope.csv"), ex("$DIR/empty.csv", "$DIR/bank.csv"), ex("$DIR/fields.csv", "$DIR/bank.csv"),
      ex("$DIR/amount.csv", "$DIR/bank.csv"), ex("$DIR/date.csv", "$DIR/bank.csv"), ex("$DIR/bigbank.csv", "$DIR/bigledger.csv"),
      ex("12.05", call="parse_amount"), ex("-0.00", call="parse_amount"),
      ex("007.10", call="parse_amount"), ex("1.5", call="parse_amount"), ex("+1.50", call="parse_amount"), ex("1,50", call="parse_amount"),
      ex("12345678901.00", call="parse_amount"), ex("9999999999.99", call="parse_amount"),
      ex(" 1.00", call="parse_amount"), ex(1205, call="format_cents", expected="12.05"), ex(-50, call="format_cents"), ex(-100000, call="format_cents"), ex(999999999999, call="format_cents")],
     tier=2,
     types=["type Report {\n    matched: Int\n    mismatched: List<Str>\n    only_in_bank: List<Str>\n    only_in_ledger: List<Str>\n    difference: Int\n}"],
     also=["fn parse_amount(text: Str) -> Result<Int, Str>", "fn format_cents(cents: Int) -> Str"],
     files=REC_FILES, shown_files=["bank.csv", "ledger.csv", "dup.csv"],
     tags=["effects", "file", "csv", "records", "pure-core"]),
]
