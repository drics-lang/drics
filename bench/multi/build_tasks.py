#!/usr/bin/env python3
"""Build bench/multi/rstasks/*.json and tstasks/*.json from bench/tasks/*.json and the ports.

    python3 -I bench/multi/build_tasks.py

The ports (ports/rs*.py, ports/ts*.py) hold, per task, the hand-written signatures and
description, and hand-written example overrides (`args`, `expected`) for the examples whose Drics
source is not a plain literal (function literals, loop-built inputs). Every other example is
translated mechanically from its Drics source, guided by the task's Drics types:

Rust: Int -> i64, Float -> f64, Bool -> bool, Str -> String (`&str` as a parameter),
      List<T> -> Vec<T> (`&[T]` as a parameter), Map<K, V> -> HashMap<K, V>, Option -> Option,
      Result<T, Str> -> Result<T, String>, records -> structs, enums -> enums (a field whose type
      is the enum itself is boxed). A parameter whose Rust type starts with `&` gets a borrowed
      argument. fails_with R001 -> the call must panic.
TS:   Int and Float -> number, Str -> string, Bool -> boolean, List<T> -> T[], Map -> Map,
      Option<T> -> T | null, Result<T, Str> -> return T or throw an Error with the message,
      records -> plain objects, unit-only enums -> string literals, other enums -> objects with a
      `kind` tag and the port's field names. fails_with R001 -> an AssertionError (node:assert).

The parser for Drics example source is bench/xlang/build_pytasks.py's (imported, read-only).
"""

import glob
import importlib.util
import json
import os
import re
import sys

MULTI = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(MULTI)
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(BENCH, "xlang"))
from build_pytasks import Parser  # noqa: E402


def load_ports(prefix):
    ports = {}
    for path in sorted(glob.glob(os.path.join(MULTI, "ports", prefix + "*.py"))):
        spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], path)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        ports.update(m.PORTS)
    return ports


# ---------------------------------------------------------------- Drics types

def parse_type(s):
    s = s.strip()
    m = re.match(r"^([A-Za-z_][A-Za-z0-9_]*)\s*(?:<(.*)>)?$", s, re.S)
    if not m:
        raise ValueError(f"cannot parse type {s!r}")
    name, inner = m.group(1), m.group(2)
    args = []
    if inner:
        depth, cur = 0, ""
        for c in inner:
            if c == "<":
                depth += 1
            elif c == ">":
                depth -= 1
            if c == "," and depth == 0:
                args.append(parse_type(cur))
                cur = ""
            else:
                cur += c
        args.append(parse_type(cur))
    return (name, args)


class Types:
    """Records and enums declared by a task (its `types`, plus a port's `extra_types`)."""

    def __init__(self, decls):
        self.records, self.enums, self.variant_of = {}, {}, {}
        for d in decls:
            m = re.match(r"\s*(type|enum)\s+([A-Za-z_]\w*)\s*\{(.*)\}\s*$", d, re.S)
            kind, name, body = m.group(1), m.group(2), m.group(3)
            if kind == "type":
                fields = []
                for line in re.split(r"[\n,]", body):
                    line = line.strip()
                    if line:
                        f, _, t = line.partition(":")
                        fields.append((f.strip(), parse_type(t)))
                self.records[name] = fields
            else:
                variants = {}
                for v in re.findall(r"([A-Za-z_]\w*)\s*(\(([^()]*(?:<[^<>]*>[^()]*)*)\))?\s*,?", body):
                    vname, _, args = v
                    types = []
                    if args.strip():
                        depth, cur = 0, ""
                        for c in args:
                            if c == "<":
                                depth += 1
                            elif c == ">":
                                depth -= 1
                            if c == "," and depth == 0:
                                types.append(parse_type(cur))
                                cur = ""
                            else:
                                cur += c
                        if cur.strip():
                            types.append(parse_type(cur))
                    variants[vname] = types
                    self.variant_of[vname] = name
                self.enums[name] = variants

    def unit_only(self, enum):
        return all(not ts for ts in self.enums[enum].values())


# ---------------------------------------------------------------- Rust

def rs_type(t, ref=False):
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
        return ("&[" + rs_type(args[0]) + "]") if ref else ("Vec<" + rs_type(args[0]) + ">")
    if name == "Map":
        return ("&" if ref else "") + f"HashMap<{rs_type(args[0])}, {rs_type(args[1])}>"
    if name == "Option":
        return f"Option<{rs_type(args[0])}>"
    if name == "Result":
        return f"Result<{rs_type(args[0])}, {rs_type(args[1])}>"
    return ("&" if ref else "") + name


def rs_str(s):
    out = []
    for c in s:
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
        elif ord(c) < 32 or ord(c) == 127:
            out.append("\\u{%x}" % ord(c))
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


HM = "std::collections::HashMap"


def rs_expr(node, t, T, ref=False):
    """Rust source for Drics expression `node` of Drics type `t`. ref: a borrowed parameter."""
    kind = node[0]
    name, targs = t
    if name == "Str":
        if kind == "lit":
            return rs_str(node[1]) if ref else rs_str(node[1]) + ".to_string()"
        if kind == "rep":
            e = f"{rs_str_src(node[1])}.repeat({rs_expr(node[2], ('Int', []), T)} as usize)"
            return "&" + e if ref else e
        if kind == "add":
            e = f"format!(\"{{}}{{}}\", {rs_expr(node[1], t, T, True)}, {rs_expr(node[2], t, T, True)})"
            return "&" + e if ref else e
        raise ValueError(f"Str expression {kind}")
    if name in ("Int", "Float", "Bool"):
        if kind == "lit":
            v = node[1]
            if isinstance(v, bool):
                return "true" if v else "false"
            if name == "Float" and isinstance(v, int):
                return f"{v}.0"
            return repr(v)
        if kind == "neg":
            return "-" + rs_expr(node[1], t, T)
        raise ValueError(f"number expression {kind}")
    if name == "List":
        if kind == "list":
            items = ", ".join(rs_expr(x, targs[0], T) for x in node[1])
            if not node[1] and not ref and targs[0][0] not in ("Int", "Float", "Bool"):
                # `got == vec![]` cannot infer the element type when it is not a primitive (E0283).
                return f"Vec::<{rs_type(targs[0])}>::new()"
            return f"&[{items}]" if ref else f"vec![{items}]"
        if kind == "add":
            e = f"[{rs_expr(node[1], t, T)}, {rs_expr(node[2], t, T)}].concat()"
            return "&" + e if ref else e
        raise ValueError(f"List expression {kind}")
    if name == "Map":
        if kind == "map":
            if not node[1]:
                e = f"{HM}::new()"
            else:
                e = f"{HM}::from([" + ", ".join(
                    f"({rs_expr(k, targs[0], T)}, {rs_expr(v, targs[1], T)})" for k, v in node[1]) + "])"
            return "&" + e if ref else e
        if kind == "call" and node[1] == "Map":
            return ("&" if ref else "") + f"{HM}::new()"
        raise ValueError(f"Map expression {kind}")
    if name == "Option":
        if kind == "name" and node[1] == "None":
            return "None"
        if kind == "call" and node[1] == "Some":
            return f"Some({rs_expr(node[2][0], targs[0], T)})"
        raise ValueError("Option expression")
    if name == "Result":
        if kind == "call" and node[1] == "Ok":
            return f"Ok({rs_expr(node[2][0], targs[0], T)})"
        if kind == "call" and node[1] == "Err":
            return f"Err({rs_expr(node[2][0], targs[1], T)})"
        raise ValueError("Result expression")
    if name in T.records:
        if kind != "rec" or node[1] != name:
            raise ValueError(f"expected a {name} record")
        ftypes = dict(T.records[name])
        e = name + " { " + ", ".join(f"{f}: {rs_expr(v, ftypes[f], T)}" for f, v in node[2]) + " }"
        return "&" + e if ref else e
    if name in T.enums:
        if kind == "name":
            vname, vargs = node[1], []
        elif kind == "call":
            vname, vargs = node[1], node[2]
        else:
            raise ValueError(f"expected a {name} variant")
        vtypes = T.enums[name][vname]
        parts = []
        for a, at in zip(vargs, vtypes):
            s = rs_expr(a, at, T)
            if at[0] == name:
                s = f"Box::new({s})"
            parts.append(s)
        e = f"{name}::{vname}" + (f"({', '.join(parts)})" if parts else "")
        return "&" + e if ref else e
    raise ValueError(f"type {name}")


def rs_str_src(node):
    if node[0] == "lit":
        return rs_str(node[1])
    raise ValueError("repeat of a non-literal")


def rs_decl(name, T):
    if name in T.records:
        fields = "\n".join(f"    {f}: {rs_type(t)}," for f, t in T.records[name])
        return f"#[derive(Debug, Clone, PartialEq)]\nstruct {name} {{\n{fields}\n}}"
    unit = T.unit_only(name)
    lines = []
    for v, ts in T.enums[name].items():
        if ts:
            parts = [f"Box<{rs_type(t)}>" if t[0] == name else rs_type(t) for t in ts]
            lines.append(f"    {v}({', '.join(parts)}),")
        else:
            lines.append(f"    {v},")
    derive = "Debug, Clone, Copy, PartialEq, Eq" if unit else "Debug, Clone, PartialEq"
    return f"#[derive({derive})]\nenum {name} {{\n" + "\n".join(lines) + "\n}"


def split_params(s):
    out, depth, cur = [], 0, ""
    for i, c in enumerate(s):
        if c in "<([":
            depth += 1
        elif c == ">" and i > 0 and s[i - 1] in "-=":
            pass  # the arrow of a function type: Rust `->`, TypeScript `=>`
        elif c in ">)]":
            depth -= 1
        if c == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += c
    if cur.strip():
        out.append(cur.strip())
    return out


def rs_sig_info(sig):
    m = re.match(r"\s*(?:pub\s+)?fn\s+(\w+)\s*(?:<[^()]*>)?\s*\((.*)\)\s*(?:->|where|$)", sig, re.S)
    if not m:
        raise ValueError(f"bad Rust signature {sig!r}")
    params = []
    for p in split_params(m.group(2)):
        pname, _, ptype = p.partition(":")
        params.append((pname.strip(), ptype.strip()))
    return m.group(1), params


# ---------------------------------------------------------------- TypeScript

def ts_str(s):
    return json.dumps(s, ensure_ascii=False).replace("\u2028", "\\u2028").replace("\u2029", "\\u2029") \
        .replace("\x7f", "\\u007f")


def ts_expr(node, t, T, port):
    kind = node[0]
    name, targs = t
    if name == "Str":
        if kind == "lit":
            return ts_str(node[1])
        if kind == "rep":
            return f"{ts_expr(node[1], t, T, port)}.repeat({ts_expr(node[2], ('Int', []), T, port)})"
        if kind == "add":
            return f"{ts_expr(node[1], t, T, port)} + {ts_expr(node[2], t, T, port)}"
    if name in ("Int", "Float", "Bool"):
        if kind == "lit":
            v = node[1]
            if isinstance(v, bool):
                return "true" if v else "false"
            return repr(v)
        if kind == "neg":
            return "-" + ts_expr(node[1], t, T, port)
    if name == "List":
        if kind == "list":
            return "[" + ", ".join(ts_expr(x, targs[0], T, port) for x in node[1]) + "]"
        if kind == "add":
            return f"[...{ts_expr(node[1], t, T, port)}, ...{ts_expr(node[2], t, T, port)}]"
    if name == "Map":
        if kind == "map":
            if not node[1]:
                return "new Map()"
            return "new Map([" + ", ".join(
                f"[{ts_expr(k, targs[0], T, port)}, {ts_expr(v, targs[1], T, port)}]" for k, v in node[1]) + "])"
        if kind == "call" and node[1] == "Map":
            return "new Map()"
    if name == "Option":
        if kind == "name" and node[1] == "None":
            return "null"
        if kind == "call" and node[1] == "Some":
            return ts_expr(node[2][0], targs[0], T, port)
    if name in T.records and kind == "rec":
        ftypes = dict(T.records[name])
        return "{ " + ", ".join(f"{f}: {ts_expr(v, ftypes[f], T, port)}" for f, v in node[2]) + " }"
    if name in T.enums:
        if kind == "name":
            vname, vargs = node[1], []
        elif kind == "call":
            vname, vargs = node[1], node[2]
        else:
            raise ValueError(f"expected a {name} variant")
        if T.unit_only(name):
            return ts_str(vname)
        fields = port["variant_fields"].get(vname, [])
        vtypes = T.enums[name][vname]
        if len(fields) != len(vtypes):
            raise ValueError(f"variant_fields for {vname}: {fields} vs {len(vtypes)} fields")
        parts = [f'kind: "{vname}"'] + [f"{f}: {ts_expr(a, at, T, port)}"
                                         for f, a, at in zip(fields, vargs, vtypes)]
        return "{ " + ", ".join(parts) + " }"
    raise ValueError(f"TS: cannot translate {kind} as {name}")


def ts_type(t):
    name, args = t
    if name in ("Int", "Float"):
        return "number"
    if name == "Bool":
        return "boolean"
    if name == "Str":
        return "string"
    if name == "List":
        inner = ts_type(args[0])
        return f"({inner})[]" if "|" in inner else f"{inner}[]"
    if name == "Map":
        return f"Map<{ts_type(args[0])}, {ts_type(args[1])}>"
    if name == "Option":
        return f"{ts_type(args[0])} | null"
    return name


def ts_decl(name, T, port):
    if name in T.records:
        fields = "\n".join(f"  {f}: {ts_type(t)};" for f, t in T.records[name])
        return f"export interface {name} {{\n{fields}\n}}"
    if T.unit_only(name):
        return f"export type {name} = " + " | ".join(f'"{v}"' for v in T.enums[name]) + ";"
    alts = []
    for v, ts in T.enums[name].items():
        fields = port["variant_fields"].get(v, [])
        alts.append("  | { kind: \"" + v + "\"" + "".join(f"; {f}: {ts_type(t)}" for f, t in zip(fields, ts)) + " }")
    return f"export type {name} =\n" + "\n".join(alts) + ";"


def ts_sig_info(sig):
    m = re.match(r"\s*(?:export\s+)?function\s+(\w+)\s*(?:<[^()]*>)?\s*\((.*)\)\s*:", sig, re.S)
    if not m:
        raise ValueError(f"bad TS signature {sig!r}")
    return m.group(1), [p.partition(":")[0].strip() for p in split_params(m.group(2))]


# ---------------------------------------------------------------- build

def specs_of(task):
    return [task["function"]] + list(task.get("also", []))


def build_one(task, port, lang):
    T = Types(task.get("types", []) + port.get("extra_types", []))
    specs = {s["name"]: s for s in specs_of(task)}
    main = task["function"]["name"]
    sig_info = {}
    for sig in port["sigs"]:
        n, ps = (rs_sig_info if lang == "rust" else ts_sig_info)(sig)
        sig_info[n] = ps
    examples = []
    for k, ex in enumerate(task["examples"], 1):
        call = ex.get("call", main)
        spec = specs[call]
        ov_args = port.get("args", {}).get(k)
        ov_exp = port.get("expected", {}).get(k)
        if ov_args is not None:
            args = ov_args
        else:
            args = []
            for a, p, (pn, pt) in zip(ex["args"], spec["params"],
                                      sig_info[call] if lang == "rust" else [(x, None) for x in sig_info[call]]):
                node = Parser(a).parse()
                dt = parse_type(p["type"])
                if lang == "rust":
                    args.append(rs_expr(node, dt, T, ref=pt.startswith("&")))
                else:
                    args.append(ts_expr(node, dt, T, port))
        rt = parse_type(spec["returns"])
        if "fails_with" in ex:
            expect = {"kind": "precondition"}
        elif ov_exp is not None:
            expect = ov_exp
        else:
            node = Parser(ex["expected"]).parse()
            if lang == "rust":
                expect = {"kind": "returns", "value": rs_expr(node, rt, T)}
            else:
                if rt[0] == "Result":
                    if node[0] == "call" and node[1] == "Err":
                        expect = {"kind": "raises", "message": ts_expr(node[2][0], ("Str", []), T, port)}
                    else:
                        expect = {"kind": "returns", "value": ts_expr(node[2][0], rt[1][0], T, port)}
                else:
                    expect = {"kind": "returns", "value": ts_expr(node, rt, T, port)}
        examples.append({"call": call, "args": args, "expect": expect,
                         "display": display(lang, call, args, expect)})
    out = {"id": task["id"], "title": port.get("title", task["title"]), "difficulty": task["difficulty"],
           "tier": task.get("tier", 1), "description": port["description"].strip(),
           "signatures": port["sigs"],
           "functions": [{"name": n, "nparams": len(ps), "params": [p if isinstance(p, str) else p[0] for p in ps]}
                         for n, ps in sig_info.items()],
           "has_types": bool(T.records or T.enums), "examples": examples}
    for key in ("files", "shown_files", "env"):
        if key in task:
            out[key] = task[key]
    if port.get("forbidden"):
        out["forbidden"] = port["forbidden"]
    out["spared"] = port.get("spared", [])
    return out


def display(lang, call, args, expect):
    c = f"{call}({', '.join(args)})".replace("std::collections::", "")
    if lang == "rust":
        if expect["kind"] == "precondition":
            return f"{c}  // panics: precondition broken"
        return f"{c} == {expect['value']}".replace("std::collections::", "")
    if expect["kind"] == "returns":
        return f"{c}  // returns {expect['value']}"
    if expect["kind"] == "raises":
        return f"{c}  // throws Error({expect['message']})"
    return f"{c}  // throws AssertionError: precondition broken"


def declarations(lang, task, port):
    """The generated type declarations for a task, for writing its description."""
    T = Types(task.get("types", []) + port.get("extra_types", []))
    names = list(T.records) + list(T.enums)
    if lang == "rust":
        return "\n\n".join(rs_decl(n, T) for n in names)
    return "\n\n".join(ts_decl(n, T, port) for n in names)


def main(argv):
    """build_tasks.py [rust|ts] [FIRST-LAST]: build one language, or one range of task numbers."""
    bad = 0
    lo, hi = 1, 999
    if len(argv) > 2:
        lo, hi = (int(x) for x in argv[2].split("-"))
    for lang, prefix, folder in (("rust", "rs", "rstasks"), ("ts", "ts", "tstasks")):
        if len(argv) > 1 and argv[1] != lang:
            continue
        ports = load_ports(prefix)
        os.makedirs(os.path.join(MULTI, folder), exist_ok=True)
        n = 0
        for path in sorted(glob.glob(os.path.join(BENCH, "tasks", "*.json"))):
            task = json.load(open(path, encoding="utf-8"))
            tid = task["id"][:3]
            if not lo <= int(tid) <= hi:
                continue
            if tid not in ports:
                print(f"{lang}: missing port {task['id']}")
                bad += 1
                continue
            try:
                t = build_one(task, ports[tid], lang)
            except Exception as e:
                print(f"{lang}: {task['id']}: {type(e).__name__}: {e}")
                bad += 1
                continue
            with open(os.path.join(MULTI, folder, task["id"] + ".json"), "w", encoding="utf-8") as f:
                json.dump(t, f, indent=2, ensure_ascii=False)
            n += 1
        print(f"{lang}: built {n} tasks")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
