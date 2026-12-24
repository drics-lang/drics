"""DricsBench 200: one source for tasks 056-170 in five languages.

Each batch file (sNNN.py in this folder) holds `SPECS`, a list of `task(...)` specs. A spec gives the
Drics signature and types, one description template, and examples whose inputs are plain Python
values. build200.py turns a spec into:

  bench/tasks/NNN-slug.json                 the Drics task (args/expected as Drics source)
  bench/xlang/ports/b200/built/NNN-slug.json  the Python, Rust, TypeScript and Go ports (signatures,
                                            description, every example's args and expected value)
  bench/xlang/pytasks, bench/multi/{rs,ts,go}tasks   through the builders' own build functions

The expected values come from the Python reference (bench/xlang/reference/NNN-slug.py), run as
the oracle on every example; an example may also state `expected=` and then the oracle must agree.
The other four references must then match the oracle through their own graders.

Values (type-directed by the Drics types of the signature):
  Int, Float, Str, Bool -> Python int, float, str, bool;  List -> list;  Map -> dict;
  Option -> None or the value;  a record -> a dict of its fields (or a tuple in field order);
  a unit enum variant -> its name ("Red");  a variant with fields -> a tuple ("Num", 5);
  a function -> Fn(drics=..., py=..., rs=..., ts=..., go=...) with source for each language.
Expected: a value, Err("msg") for a Result's error, or `fails=True` on the example (R001).

Description template tokens (rendered per language):
  <<types>>            "Declare this type exactly:" and the declarations (added at the start if absent)
  <<err:MSG>>          Drics `return Err("MSG")`, Python `raise ValueError("MSG")`, Rust `return Err("MSG")`,
                       TS `throw new Error("MSG")`, Go `return an error with the message "MSG"`
  <<errv:MSG>>         the error as a value: Err("MSG") / ValueError("MSG") / Err("MSG") / Error("MSG") / an error "MSG"
  <<ok:X>>             Ok(X) / X / Ok(X) / X / X with a nil error
  <<none>>             None / None / None / null / nil
  <<some:X>>           Some(X) / X / Some(X) / X / a pointer to X
  <<true>> <<false>>   true / True / true / true / true
  <<requires:COND>>    the precondition rule (Drics `requires`, Python `assert`, Rust `assert!`, TS
                       node:assert, Go panic), COND in words or neutral notation
  <<ensures:COND>>     the postcondition rule, likewise
  <<lang:d|py|rs|ts|go>>  literal text per language, in that order, separated by `|`
The purity or effect rule and the error-reporting rule are appended per language.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
XLANG = os.path.dirname(os.path.dirname(HERE))
BENCH = os.path.dirname(XLANG)
MULTI = os.path.join(BENCH, "multi")
sys.dont_write_bytecode = True
for _p in (XLANG, MULTI):
    if _p not in sys.path:
        sys.path.insert(0, _p)
from build_tasks import Types, parse_type, rs_decl, ts_decl  # noqa: E402
from build_gotasks import go_decl, go_str, go_float  # noqa: E402

LANGS = ("drics", "py", "rs", "ts", "go")
HM = "std::collections::HashMap"


class Fn:
    def __init__(self, drics, py, rs, ts, go):
        self.src = {"drics": drics, "py": py, "rs": rs, "ts": ts, "go": go}


class Err:
    def __init__(self, msg):
        self.msg = msg

    def __eq__(self, o):
        return isinstance(o, Err) and o.msg == self.msg

    def __repr__(self):
        return f"Err({self.msg!r})"


class Ok:
    def __init__(self, v):
        self.v = v

    def __eq__(self, o):
        return isinstance(o, Ok) and o.v == self.v

    def __repr__(self):
        return f"Ok({self.v!r})"


_MISSING = object()


def ex(*args, expected=_MISSING, call=None, fails=False, uses=None, note=None):
    d = {"args": list(args), "call": call, "fails": fails, "uses": uses}
    if expected is not _MISSING:
        d["expected"] = expected
    return d


def task(id, title, difficulty, sig, desc, examples, tier=1, tags=(), types=(), also=(), contracts=(),
         variant_fields=None, files=None, env=None, shown_files=None, sigs=None, forbidden=None):
    return {"id": id, "title": title, "difficulty": difficulty, "sig": sig, "desc": desc,
            "examples": examples, "tier": tier, "tags": list(tags), "types": list(types),
            "also": list(also), "contracts": list(contracts), "variant_fields": variant_fields or {},
            "files": files, "env": env, "shown_files": shown_files, "sigs": sigs or {},
            "forbidden": forbidden or {}}


# ---------------------------------------------------------------- Drics signatures

def parse_sig(line):
    """'fn name<T: Ord>(a: List<T>, f: Fn(Int) -> Int uses e) -> R uses File, e' -> dict."""
    m = re.match(r"\s*fn\s+(\w+)\s*(<[^()]*>)?\s*\(", line)
    if not m:
        raise ValueError(f"bad Drics signature {line!r}")
    name, generics = m.group(1), m.group(2)
    i = m.end() - 1
    depth, j = 0, i
    while True:
        if line[j] == "(":
            depth += 1
        elif line[j] == ")":
            depth -= 1
            if depth == 0:
                break
        j += 1
    inner = line[i + 1:j]
    params = []
    for p in split_top(inner):
        pn, _, pt = p.partition(":")
        params.append({"name": pn.strip(), "type": pt.strip()})
    rest = line[j + 1:].strip()
    ret, uses = "Unit", []
    if rest.startswith("->"):
        rest = rest[2:].strip()
        mu = re.search(r"\buses\b(?![^<]*>)", rest)
        if mu and not _inside_angle(rest, mu.start()):
            ret, uses = rest[:mu.start()].strip(), [u.strip() for u in rest[mu.end():].split(",") if u.strip()]
        else:
            ret = rest
    elif rest.startswith("uses"):
        uses = [u.strip() for u in rest[4:].split(",") if u.strip()]
    return {"name": name, "generics": generics, "params": params, "returns": ret, "uses": uses}


def _inside_angle(s, k):
    return s[:k].count("<") > s[:k].count(">")


def split_top(s):
    parts, depth, cur = [], 0, ""
    for k, c in enumerate(s):
        if c in "<([":
            depth += 1
        elif c == ">" and k > 0 and s[k - 1] == "-":
            pass
        elif c in ">)]":
            depth -= 1
        if c == "," and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += c
    if cur.strip():
        parts.append(cur)
    return [p.strip() for p in parts if p.strip()]


def fn_type(t):
    """'Fn(Int, Str) -> Bool uses e' -> ([types], ret) or None."""
    m = re.match(r"^Fn\((.*)\)\s*->\s*(.*?)(\s+uses\s+.*)?$", t.strip(), re.S)
    if not m:
        return None
    return [x for x in split_top(m.group(1))], m.group(2).strip()


def ptype(t):
    return parse_type(t)


def tstr(t):
    name, args = t
    return name + (f"<{', '.join(tstr(a) for a in args)}>" if args else "")


# ---------------------------------------------------------------- serializers

def drics_str(s):
    out = []
    for i, c in enumerate(s):
        if c == "\\":
            out.append("\\\\")
        elif c == '"':
            out.append('\\"')
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif c == "\r":
            out.append("\\r")
        elif c == "$" and s[i + 1:i + 2] == "{":
            out.append("\\$")
        elif ord(c) < 32 or ord(c) == 127:
            raise ValueError(f"Drics string literals cannot hold control character {ord(c)}")
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


def upper_snake(v):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", v).upper()


class Ctx:
    def __init__(self, spec):
        self.T = Types(spec["types"])
        self.vf = spec["variant_fields"]
        self.spec = spec

    def rec_fields(self, name):
        return self.T.records[name]

    def norm_rec(self, name, v):
        fields = self.rec_fields(name)
        if isinstance(v, dict):
            if set(v) != {f for f, _ in fields}:
                raise ValueError(f"record {name}: fields {sorted(v)} vs {[f for f, _ in fields]}")
            return [(f, t, v[f]) for f, t in fields]
        if isinstance(v, (tuple, list)) and len(v) == len(fields):
            return [(f, t, x) for (f, t), x in zip(fields, v)]
        raise ValueError(f"record {name}: bad value {v!r}")

    def norm_variant(self, enum, v):
        if isinstance(v, str):
            vname, vargs = v, []
        elif isinstance(v, tuple) and v and isinstance(v[0], str):
            vname, vargs = v[0], list(v[1:])
        else:
            raise ValueError(f"enum {enum}: bad value {v!r}")
        if vname not in self.T.enums[enum]:
            raise ValueError(f"enum {enum}: no variant {vname}")
        vtypes = self.T.enums[enum][vname]
        if len(vtypes) != len(vargs):
            raise ValueError(f"variant {vname}: {len(vargs)} values for {len(vtypes)} fields")
        return vname, list(zip(vtypes, vargs))

    def fields_of(self, vname, n):
        f = self.vf.get(vname, [])
        if len(f) != n:
            raise ValueError(f"variant_fields[{vname!r}] must name {n} fields")
        return f


def ser(lang, v, t, cx, ref=False):
    """Source text of value v, of Drics type t (parsed), in language lang."""
    if isinstance(v, Fn):
        return v.src[lang]
    name, args = t
    f = globals()["_ser_" + lang]
    return f(v, t, cx, ref)


def _check_prim(v, name):
    if name == "Int" and not (isinstance(v, int) and not isinstance(v, bool)):
        raise ValueError(f"expected an Int, got {v!r}")
    if name == "Bool" and not isinstance(v, bool):
        raise ValueError(f"expected a Bool, got {v!r}")
    if name == "Str" and not isinstance(v, str):
        raise ValueError(f"expected a Str, got {v!r}")
    if name == "Float" and not isinstance(v, (int, float)) or name == "Float" and isinstance(v, bool):
        raise ValueError(f"expected a Float, got {v!r}")


def _float_src(v):
    r = repr(float(v))
    if "e" in r or "inf" in r or "nan" in r:
        raise ValueError(f"float {v!r}: write it without an exponent")
    return r


def _ser_drics(v, t, cx, ref=False):
    name, args = t
    if name in ("Int", "Bool", "Str", "Float"):
        _check_prim(v, name)
        if name == "Int":
            return str(v)
        if name == "Float":
            return _float_src(v)
        if name == "Bool":
            return "true" if v else "false"
        return drics_str(v)
    if name == "List":
        return "[" + ", ".join(ser("drics", x, args[0], cx) for x in v) + "]"
    if name == "Map":
        ty = f"Map<{tstr(args[0])}, {tstr(args[1])}>"
        sets = "".join(f" m[{ser('drics', k, args[0], cx)}] = {ser('drics', x, args[1], cx)};" for k, x in v.items())
        return f"{{ let mut m: {ty} = Map();{sets} m }}"
    if name == "Option":
        return "None" if v is None else f"Some({ser('drics', v, args[0], cx)})"
    if name == "Result":
        if isinstance(v, Err):
            return f"Err({drics_str(v.msg)})"
        return f"Ok({ser('drics', v.v if isinstance(v, Ok) else v, args[0], cx)})"
    if name in cx.T.records:
        return name + " { " + ", ".join(f"{f}: {ser('drics', x, ft, cx)}" for f, ft, x in cx.norm_rec(name, v)) + " }"
    if name in cx.T.enums:
        vname, pairs = cx.norm_variant(name, v)
        if not pairs:
            return vname
        return vname + "(" + ", ".join(ser("drics", x, at, cx) for at, x in pairs) + ")"
    raise ValueError(f"Drics: type {tstr(t)}")


def _ser_py(v, t, cx, ref=False):
    name, args = t
    if name in ("Int", "Bool", "Str", "Float"):
        _check_prim(v, name)
        if name == "Float":
            return _float_src(v)
        return repr(v)
    if name == "List":
        return "[" + ", ".join(ser("py", x, args[0], cx) for x in v) + "]"
    if name == "Map":
        return "{" + ", ".join(f"{ser('py', k, args[0], cx)}: {ser('py', x, args[1], cx)}" for k, x in v.items()) + "}"
    if name == "Option":
        return "None" if v is None else ser("py", v, args[0], cx)
    if name in cx.T.records:
        return name + "(" + ", ".join(f"{f}={ser('py', x, ft, cx)}" for f, ft, x in cx.norm_rec(name, v)) + ")"
    if name in cx.T.enums:
        vname, pairs = cx.norm_variant(name, v)
        if cx.T.unit_only(name):
            return f"{name}.{upper_snake(vname)}"
        fields = cx.fields_of(vname, len(pairs))
        return vname + "(" + ", ".join(f"{fn}={ser('py', x, at, cx)}" for fn, (at, x) in zip(fields, pairs)) + ")"
    raise ValueError(f"Python: type {tstr(t)}")


def _rs_type(t, cx, ref=False):
    name, args = t
    if name == "Int":
        return "i64"
    if name == "Float":
        return "f64"
    if name == "Bool":
        return "bool"
    if name == "Str":
        return "&str" if ref else "String"
    if name == "List":
        return ("&[" + _rs_type(args[0], cx) + "]") if ref else ("Vec<" + _rs_type(args[0], cx) + ">")
    if name == "Map":
        return ("&" if ref else "") + f"HashMap<{_rs_type(args[0], cx)}, {_rs_type(args[1], cx)}>"
    if name == "Option":
        return f"Option<{_rs_type(args[0], cx)}>"
    if name == "Result":
        return f"Result<{_rs_type(args[0], cx)}, {_rs_type(args[1], cx)}>"
    return ("&" if ref else "") + name


def _rs_str(s):
    from build_tasks import rs_str
    return rs_str(s)


def _ser_rs(v, t, cx, ref=False):
    name, args = t
    amp = "&" if ref else ""
    if name in ("Int", "Bool", "Float"):
        _check_prim(v, name)
        if name == "Float":
            return _float_src(v)
        if name == "Bool":
            return "true" if v else "false"
        return str(v)
    if name == "Str":
        _check_prim(v, name)
        return _rs_str(v) if ref else _rs_str(v) + ".to_string()"
    if name == "List":
        items = ", ".join(ser("rs", x, args[0], cx) for x in v)
        if ref:
            return f"&[{items}]"
        if not v:
            return f"Vec::<{_rs_type(args[0], cx)}>::new()"
        return f"vec![{items}]"
    if name == "Map":
        if not v:
            e = f"{HM}::<{_rs_type(args[0], cx)}, {_rs_type(args[1], cx)}>::new()"
        else:
            e = f"{HM}::from([" + ", ".join(f"({ser('rs', k, args[0], cx)}, {ser('rs', x, args[1], cx)})"
                                            for k, x in v.items()) + "])"
        return amp + e
    if name == "Option":
        return "None" if v is None else f"Some({ser('rs', v, args[0], cx)})"
    if name == "Result":
        if isinstance(v, Err):
            return f"Err({_rs_str(v.msg)}.to_string())"
        return f"Ok({ser('rs', v.v if isinstance(v, Ok) else v, args[0], cx)})"
    if name in cx.T.records:
        return amp + name + " { " + ", ".join(f"{f}: {ser('rs', x, ft, cx)}" for f, ft, x in cx.norm_rec(name, v)) + " }"
    if name in cx.T.enums:
        vname, pairs = cx.norm_variant(name, v)
        parts = []
        for at, x in pairs:
            s = ser("rs", x, at, cx)
            if at[0] == name:
                s = f"Box::new({s})"
            parts.append(s)
        return amp + f"{name}::{vname}" + (f"({', '.join(parts)})" if parts else "")
    raise ValueError(f"Rust: type {tstr(t)}")


def _ts_str(s):
    return json.dumps(s, ensure_ascii=False).replace("\u2028", "\\u2028").replace("\u2029", "\\u2029") \
        .replace("\x7f", "\\u007f")


def _ser_ts(v, t, cx, ref=False):
    name, args = t
    if name in ("Int", "Bool", "Float"):
        _check_prim(v, name)
        if name == "Bool":
            return "true" if v else "false"
        return _float_src(v) if name == "Float" else str(v)
    if name == "Str":
        _check_prim(v, name)
        return _ts_str(v)
    if name == "List":
        return "[" + ", ".join(ser("ts", x, args[0], cx) for x in v) + "]"
    if name == "Map":
        if not v:
            return "new Map()"
        return "new Map([" + ", ".join(f"[{ser('ts', k, args[0], cx)}, {ser('ts', x, args[1], cx)}]" for k, x in v.items()) + "])"
    if name == "Option":
        return "null" if v is None else ser("ts", v, args[0], cx)
    if name in cx.T.records:
        return "{ " + ", ".join(f"{f}: {ser('ts', x, ft, cx)}" for f, ft, x in cx.norm_rec(name, v)) + " }"
    if name in cx.T.enums:
        vname, pairs = cx.norm_variant(name, v)
        if cx.T.unit_only(name):
            return _ts_str(vname)
        fields = cx.fields_of(vname, len(pairs))
        return "{ " + ", ".join([f'kind: "{vname}"'] + [f"{fn}: {ser('ts', x, at, cx)}"
                                                        for fn, (at, x) in zip(fields, pairs)]) + " }"
    raise ValueError(f"TS: type {tstr(t)}")


def _go_type(t, cx=None):
    name, args = t
    m = {"Int": "int", "Float": "float64", "Bool": "bool", "Str": "string"}
    if name in m:
        return m[name]
    if name == "List":
        return "[]" + _go_type(args[0], cx)
    if name == "Map":
        return f"map[{_go_type(args[0], cx)}]{_go_type(args[1], cx)}"
    if name == "Option":
        return "*" + _go_type(args[0], cx)
    return name


def _ser_go(v, t, cx, ref=False):
    name, args = t
    if name in ("Int", "Bool", "Float"):
        _check_prim(v, name)
        if name == "Bool":
            return "true" if v else "false"
        return go_float(v) if name == "Float" else str(v)
    if name == "Str":
        _check_prim(v, name)
        return go_str(v)
    if name == "List":
        return _go_type(t) + "{" + ", ".join(ser("go", x, args[0], cx) for x in v) + "}"
    if name == "Map":
        return _go_type(t) + "{" + ", ".join(f"{ser('go', k, args[0], cx)}: {ser('go', x, args[1], cx)}" for k, x in v.items()) + "}"
    if name == "Option":
        if v is None:
            return f"(*{_go_type(args[0])})(nil)"
        return f"bench_ptr[{_go_type(args[0])}]({ser('go', v, args[0], cx)})"
    if name in cx.T.records:
        return name + "{" + ", ".join(f"{f}: {ser('go', x, ft, cx)}" for f, ft, x in cx.norm_rec(name, v)) + "}"
    if name in cx.T.enums:
        vname, pairs = cx.norm_variant(name, v)
        if cx.T.unit_only(name):
            return vname
        fields = cx.fields_of(vname, len(pairs))
        return vname + "{" + ", ".join(f"{fn}: {ser('go', x, at, cx)}" for fn, (at, x) in zip(fields, pairs)) + "}"
    raise ValueError(f"Go: type {tstr(t)}")


# ---------------------------------------------------------------- signatures per language

def _py_type(t, cx):
    if isinstance(t, str):
        ft = fn_type(t)
        if ft:
            ps, r = ft
            return f"Callable[[{', '.join(_py_type(p, cx) for p in ps)}], {_py_type(r, cx)}]"
        t = ptype(t)
    name, args = t
    m = {"Int": "int", "Float": "float", "Bool": "bool", "Str": "str"}
    if name in m:
        return m[name]
    if name == "List":
        return f"list[{_py_type(args[0], cx)}]"
    if name == "Map":
        return f"dict[{_py_type(args[0], cx)}, {_py_type(args[1], cx)}]"
    if name == "Option":
        return f"{_py_type(args[0], cx)} | None"
    if name == "Result":
        return _py_type(args[0], cx)
    return name


def _ts_type(t, cx):
    if isinstance(t, str):
        ft = fn_type(t)
        if ft:
            ps, r = ft
            return "(" + ", ".join(f"{chr(97 + i)}: {_ts_type(p, cx)}" for i, p in enumerate(ps)) + f") => {_ts_type(r, cx)}"
        t = ptype(t)
    name, args = t
    m = {"Int": "number", "Float": "number", "Bool": "boolean", "Str": "string"}
    if name in m:
        return m[name]
    if name == "List":
        inner = _ts_type(args[0], cx)
        return f"({inner})[]" if "|" in inner else f"{inner}[]"
    if name == "Map":
        return f"Map<{_ts_type(args[0], cx)}, {_ts_type(args[1], cx)}>"
    if name == "Option":
        return f"{_ts_type(args[0], cx)} | null"
    if name == "Result":
        return _ts_type(args[0], cx)
    return name


def _rs_param(t, cx):
    ft = fn_type(t)
    if ft:
        ps, r = ft
        return f"impl Fn({', '.join(_rs_type(ptype(p), cx) for p in ps)}) -> {_rs_type(ptype(r), cx)}"
    pt = ptype(t)
    return _rs_type(pt, cx, ref=pt[0] not in ("Int", "Float", "Bool", "Option") and not
                    (pt[0] in cx.T.enums and cx.T.unit_only(pt[0])))


def _go_param(t, cx):
    ft = fn_type(t)
    if ft:
        ps, r = ft
        return f"func({', '.join(_go_type(ptype(p), cx) for p in ps)}) {_go_ret(r, cx)}"
    return _go_type(ptype(t), cx)


def _go_ret(r, cx):
    rt = ptype(r)
    if rt[0] == "Result":
        return f"({_go_type(rt[1][0], cx)}, error)"
    return _go_type(rt, cx)


def auto_sig(lang, s, cx):
    if s["generics"]:
        raise ValueError(f"{s['name']}: generic signature: give sigs[{lang!r}] by hand")
    ret = s["returns"]
    rt = ptype(ret)
    if lang == "py":
        ps = ", ".join(f"{p['name']}: {_py_type(p['type'], cx)}" for p in s["params"])
        tail = "  # raises ValueError on error" if rt[0] == "Result" else ""
        return f"def {s['name']}({ps}) -> {_py_type(rt, cx)}{tail}"
    if lang == "rs":
        ps = ", ".join(f"{p['name']}: {_rs_param(p['type'], cx)}" for p in s["params"])
        return f"fn {s['name']}({ps}) -> {_rs_type(rt, cx)}"
    if lang == "ts":
        ps = ", ".join(f"{p['name']}: {_ts_type(p['type'], cx)}" for p in s["params"])
        return f"export function {s['name']}({ps}): {_ts_type(rt, cx)}"
    if lang == "go":
        ps = ", ".join(f"{p['name']} {_go_param(p['type'], cx)}" for p in s["params"])
        return f"func {s['name']}({ps}) {_go_ret(ret, cx)}"
    raise ValueError(lang)


def rs_param_is_ref(sig_rs, k):
    m = re.match(r"\s*(?:pub\s+)?fn\s+\w+\s*(?:<[^()]*>)?\s*\((.*)\)\s*(?:->|where|$)", sig_rs, re.S)
    from build_tasks import split_params
    ps = split_params(m.group(1))
    return ps[k].partition(":")[2].strip().startswith("&")


# ---------------------------------------------------------------- descriptions

PURE_TXT = {
    "drics": "The function must be pure: it must not declare or use any effects.",
    "py": "The function must be pure: it must not do any I/O (no files, environment variables or printing) or change global state.",
}
for _l in ("rs", "ts", "go"):
    PURE_TXT[_l] = PURE_TXT["py"]
ERRS_TXT = {
    "py": " Errors are reported by raising ValueError with exactly the given message.",
    "rs": " Errors are returned as Err(message), with exactly the given message.",
    "ts": " Errors are reported by throwing an Error whose message is exactly the given text.",
    "go": " Errors are returned as a non-nil error whose Error() is exactly the given message (for example errors.New(message)); on success the error is nil.",
}
EFFECT_WORDS = {"File": "files", "Env": "environment variables", "Clock": "the clock", "Random": "random numbers",
                "Io": "standard output"}
EFFECT_VERB = {"File": "reads", "Env": "reads", "Clock": "reads", "Random": "draws", "Io": "writes"}


def effect_text(lang, specs):
    """The purity / effect rule for the functions of a task."""
    many = len(specs) > 1
    if all(not s["uses"] for s in specs):
        if many:
            return {"drics": "Every function must be pure: none may declare or use any effects."}.get(
                lang, "Every function must be pure: no I/O (no files, environment variables or printing) and no global state.")
        return PURE_TXT[lang]
    out = []
    for s in specs:
        real = [u for u in s["uses"] if u[:1].isupper()]
        evar = [u for u in s["uses"] if u[:1].islower()]
        who = f"`{s['name']}`" if many else "The function"
        if lang == "drics":
            if not s["uses"]:
                out.append(f"{who} must be pure: it must not declare or use any effects.")
            else:
                parts = []
                if real:
                    parts.append("it " + " and ".join(f"{EFFECT_VERB[u]} {EFFECT_WORDS[u]}" for u in real))
                if evar:
                    parts.append("it has the effects of the function it is given (an effect variable)")
                out.append(f"{who} must declare exactly `uses {', '.join(s['uses'])}` and no other effect: "
                           + ", and ".join(parts) + ".")
        else:
            if not s["uses"]:
                out.append(f"{who} must be pure: it must not do any I/O (no files, environment variables or printing) or change global state.")
            else:
                parts = []
                if real:
                    parts.append(" and ".join(f"{EFFECT_VERB[u]} {EFFECT_WORDS[u]}" for u in real))
                if evar:
                    parts.append("does whatever the function it is given does")
                out.append(f"{who} " + ", and ".join(parts) + "; it must not do any other I/O" +
                           (" of its own" if evar else "") + " or change global state.")
    return " ".join(out)


TOKEN = re.compile(r"<<(\w+)(?::((?:[^<>]|<(?!<)|>(?!>))*))?>>")


def render(lang, spec, cx, decls):
    text = re.sub(r"(?<=[^\n])\n(?=[^\n \-])", " ", spec["desc"].strip())
    if decls and "<<types>>" not in text:
        text = "<<types>>" + text

    def rep(m):
        k, a = m.group(1), m.group(2)
        if k == "types":
            n = len(cx.T.records) + len(cx.T.enums)
            head = "Declare this type exactly:" if n == 1 else "Declare these types exactly:"
            return f"{head}\n\n{decls}\n\n"
        if k == "err":
            return {"drics": f'return Err("{a}")', "py": f'raise ValueError("{a}")', "rs": f'return Err("{a}")',
                    "ts": f'throw new Error("{a}")', "go": f'return an error with the message "{a}"'}[lang]
        if k == "errv":
            return {"drics": f'Err("{a}")', "py": f'ValueError("{a}")', "rs": f'Err("{a}")',
                    "ts": f'Error("{a}")', "go": f'an error "{a}"'}[lang]
        if k == "ok":
            return {"drics": f"Ok({a})", "py": a, "rs": f"Ok({a})", "ts": a, "go": f"{a} with a nil error"}[lang]
        if k == "none":
            return {"drics": "None", "py": "None", "rs": "None", "ts": "null", "go": "nil"}[lang]
        if k == "some":
            return {"drics": f"Some({a})", "py": a, "rs": f"Some({a})", "ts": a, "go": f"a pointer to {a}"}[lang]
        if k == "true":
            return "True" if lang == "py" else "true"
        if k == "false":
            return "False" if lang == "py" else "false"
        if k == "requires":
            return {"drics": f"The function must state the precondition {a} as a `requires` clause, so that a call that breaks it stops the program.",
                    "py": f"The function must check the precondition {a} with an `assert` statement, so that callers who break it get an AssertionError.",
                    "rs": f"The function must check the precondition {a} with `assert!`, so that callers who break it get a panic.",
                    "ts": f"The function must check the precondition {a} with `assert` from `node:assert`, so that callers who break it get an AssertionError.",
                    "go": f"The function must check the precondition {a} and panic when it does not hold."}[lang]
        if k == "ensures":
            return {"drics": f"The function must state the postcondition {a} as an `ensures` clause.",
                    "py": f"The function must check the postcondition {a} with an `assert` statement before returning.",
                    "rs": f"The function must check the postcondition {a} with `assert!` before returning.",
                    "ts": f"The function must check the postcondition {a} with `assert` from `node:assert` before returning.",
                    "go": f"The function must check the postcondition {a} before returning, and panic if it does not hold."}[lang]
        if k == "lang":
            parts = a.split("|")
            if len(parts) != 5:
                raise ValueError(f"<<lang:...>> needs 5 parts: {a!r}")
            return parts[LANGS.index(lang)]
        raise ValueError(f"unknown token <<{k}>>")

    text = TOKEN.sub(rep, text)
    if "<<" in text:
        raise ValueError(f"unrendered token in {text[text.index('<<'):][:40]!r}")
    specs = [spec["_main"]] + spec["_also"]
    text = text.rstrip() + " " + effect_text(lang, specs)
    if lang != "drics" and any(ptype(s["returns"])[0] == "Result" for s in specs):
        text += ERRS_TXT[lang]
    return text


def py_decl(name, cx):
    T = cx.T
    if name in T.records:
        fields = "\n".join(f"    {f}: {_py_type(t, cx)}" for f, t in T.records[name])
        return f"@dataclass\nclass {name}:\n{fields}"
    if T.unit_only(name):
        return f"class {name}(Enum):\n" + "\n".join(f"    {upper_snake(v)} = auto()" for v in T.enums[name])
    out = []
    for v, ts in T.enums[name].items():
        fields = cx.vf.get(v, [])
        body = "\n".join(f"    {f}: {_py_type(t, cx)}" for f, t in zip(fields, ts)) or "    pass"
        out.append(f"@dataclass\nclass {v}:\n{body}")
    out.append(f"{name} = " + " | ".join(T.enums[name]))
    return "\n\n".join(out)


def declarations(lang, spec, cx):
    names = list(cx.T.records) + list(cx.T.enums)
    if not names:
        return ""
    if lang == "drics":
        return "\n\n".join(spec["types"])
    port = {"variant_fields": cx.vf}
    if lang == "py":
        return "\n\n".join(py_decl(n, cx) for n in names)
    if lang == "rs":
        return "\n\n".join(rs_decl(n, cx.T) for n in names)
    if lang == "ts":
        return "\n\n".join(ts_decl(n, cx.T, port) for n in names)
    return "\n\n".join(go_decl(n, cx.T, port) for n in names)


def prepare(spec):
    """Parse the signatures once; attach _main, _also and the context."""
    spec["_main"] = parse_sig(spec["sig"])
    spec["_main"]["contracts"] = spec["contracts"]
    spec["_also"] = []
    for a in spec["also"]:
        s = parse_sig(a["sig"] if isinstance(a, dict) else a)
        s["contracts"] = a.get("contracts", []) if isinstance(a, dict) else []
        spec["_also"].append(s)
    return Ctx(spec)
