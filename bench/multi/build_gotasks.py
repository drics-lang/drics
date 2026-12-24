#!/usr/bin/env python3
"""Build bench/multi/gotasks/*.json from bench/tasks/*.json and the Go ports (ports/go*.py).

    python3 -I bench/multi/build_gotasks.py [FIRST-LAST]

Added with the 200-task extension, as build_tasks.py does for Rust and TypeScript (that file is
unchanged; this one imports its type parser). A port holds, per task, the Go signatures and
description, and example overrides (`args`, `expected`) for examples whose Drics source is not a
plain literal. Every other example is translated from its Drics source, guided by the task's types:

Go: Int -> int, Float -> float64, Bool -> bool, Str -> string, List<T> -> []T, Map<K, V> -> map[K]V,
    Option<T> -> *T (`bench_ptr(v)` builds one; nil is None), Result<T, Str> -> (T, error): Ok(x)
    expects x and a nil error, Err(m) expects an error whose message is m. Records -> structs with
    the Drics field names. Unit-only enums -> `type E int` with one constant per variant. Other enums
    -> `type E interface{ isE() }` and one struct per variant, with the port's `variant_fields`
    names. fails_with R001 -> the call must panic.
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
sys.path.insert(0, MULTI)
sys.path.insert(0, os.path.join(BENCH, "xlang"))
from build_pytasks import Parser  # noqa: E402
from build_tasks import Types, parse_type, split_params  # noqa: E402


def load_ports():
    ports = {}
    for path in sorted(glob.glob(os.path.join(MULTI, "ports", "go*.py"))):
        spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], path)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        ports.update(m.PORTS)
    return ports


def go_str(s):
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
            out.append("\\x%02x" % ord(c))
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


def go_type(t, T=None):
    name, args = t
    if name == "Int":
        return "int"
    if name == "Float":
        return "float64"
    if name == "Bool":
        return "bool"
    if name == "Str":
        return "string"
    if name == "List":
        return "[]" + go_type(args[0], T)
    if name == "Map":
        return f"map[{go_type(args[0], T)}]{go_type(args[1], T)}"
    if name == "Option":
        return "*" + go_type(args[0], T)
    if name == "Result":
        return f"({go_type(args[0], T)}, error)"
    return name


def go_float(v):
    r = repr(float(v))
    return r if ("." in r or "e" in r or "inf" in r or "nan" in r) else r + ".0"


def go_expr(node, t, T, port):
    """Go source for Drics expression `node` (bench/xlang Parser AST) of Drics type `t`."""
    kind = node[0]
    name, targs = t
    if name == "Str":
        if kind == "lit":
            return go_str(node[1])
        if kind == "rep":
            return f"strings.Repeat({go_expr(node[1], t, T, port)}, {go_expr(node[2], ('Int', []), T, port)})"
        if kind == "add":
            return f"{go_expr(node[1], t, T, port)} + {go_expr(node[2], t, T, port)}"
    if name in ("Int", "Float", "Bool"):
        if kind == "lit":
            v = node[1]
            if isinstance(v, bool):
                return "true" if v else "false"
            return go_float(v) if name == "Float" else repr(v)
        if kind == "neg":
            return "-" + go_expr(node[1], t, T, port)
    if name == "List":
        if kind == "list":
            return go_type(t) + "{" + ", ".join(go_expr(x, targs[0], T, port) for x in node[1]) + "}"
        if kind == "add":
            return (f"append(append({go_type(t)}{{}}, {go_expr(node[1], t, T, port)}...), "
                    f"{go_expr(node[2], t, T, port)}...)")
    if name == "Map":
        if kind == "map":
            return go_type(t) + "{" + ", ".join(
                f"{go_expr(k, targs[0], T, port)}: {go_expr(v, targs[1], T, port)}" for k, v in node[1]) + "}"
        if kind == "call" and node[1] == "Map":
            return go_type(t) + "{}"
    if name == "Option":
        if kind == "name" and node[1] == "None":
            return f"(*{go_type(targs[0])})(nil)"
        if kind == "call" and node[1] == "Some":
            return f"bench_ptr[{go_type(targs[0])}]({go_expr(node[2][0], targs[0], T, port)})"
    if name in T.records and kind == "rec":
        ftypes = dict(T.records[name])
        return name + "{" + ", ".join(f"{f}: {go_expr(v, ftypes[f], T, port)}" for f, v in node[2]) + "}"
    if name in T.enums:
        if kind == "name":
            vname, vargs = node[1], []
        elif kind == "call":
            vname, vargs = node[1], node[2]
        else:
            raise ValueError(f"expected a {name} variant")
        if T.unit_only(name):
            return vname
        fields = port.get("variant_fields", {}).get(vname, [])
        vtypes = T.enums[name][vname]
        if len(fields) != len(vtypes):
            raise ValueError(f"variant_fields for {vname}: {fields} vs {len(vtypes)} fields")
        return vname + "{" + ", ".join(f"{f}: {go_expr(a, at, T, port)}"
                                       for f, a, at in zip(fields, vargs, vtypes)) + "}"
    raise ValueError(f"Go: cannot translate {kind} as {name}")


def go_decl(name, T, port):
    if name in T.records:
        fields = "\n".join(f"\t{f} {go_type(t)}" for f, t in T.records[name])
        return f"type {name} struct {{\n{fields}\n}}"
    if T.unit_only(name):
        vs = list(T.enums[name])
        return (f"type {name} int\n\nconst (\n\t{vs[0]} {name} = iota\n" + "".join(f"\t{v}\n" for v in vs[1:]) + ")")
    out = [f"type {name} interface{{ is{name}() }}"]
    for v, ts in T.enums[name].items():
        fields = port.get("variant_fields", {}).get(v, [])
        body = "; ".join(f"{f} {go_type(t)}" for f, t in zip(fields, ts))
        out.append(f"type {v} struct{{{(' ' + body + ' ') if body else ''}}}")
    out.append("\n".join(f"func ({v}) is{name}() {{}}" for v in T.enums[name]))
    return "\n\n".join(out)


def declarations(task, port):
    T = Types(task.get("types", []) + port.get("extra_types", []))
    return "\n\n".join(go_decl(n, T, port) for n in list(T.records) + list(T.enums))


def go_sig_info(sig):
    m = re.match(r"\s*func\s+(\w+)\s*(?:\[[^()]*\])?\s*\(", sig)
    if not m:
        raise ValueError(f"bad Go signature {sig!r}")
    i, depth = m.end() - 1, 0
    for j in range(i, len(sig)):
        depth += {"(": 1, ")": -1}.get(sig[j], 0)
        if depth == 0:
            break
    params = [p.split()[0] for p in split_params(sig[i + 1:j]) if p.split()]
    ret = sig[j + 1:].strip()
    return m.group(1), params, bool(re.search(r"\berror\)?\s*$", ret))


def display(call, args, expect):
    c = f"{call}({', '.join(args)})"
    if expect["kind"] == "precondition":
        out = f"{c}  // panics: precondition broken"
    elif expect["kind"] == "raises":
        out = f"{c}  // returns an error: {expect['message']}"
    else:
        out = f"{c} == {expect['value']}"
    return re.sub(r"bench_ptr(\[[^\]]*\])?\(", "ptr(", out)


def build_one(task, port):
    T = Types(task.get("types", []) + port.get("extra_types", []))
    specs = {s["name"]: s for s in [task["function"]] + list(task.get("also", []))}
    main = task["function"]["name"]
    info = {}
    for sig in port["sigs"]:
        n, ps, errs = go_sig_info(sig)
        info[n] = (ps, errs)
    examples = []
    for k, ex in enumerate(task["examples"], 1):
        call = ex.get("call", main)
        spec = specs[call]
        ov_args = port.get("args", {}).get(k)
        ov_exp = port.get("expected", {}).get(k)
        if ov_args is not None:
            args = ov_args
        else:
            args = [go_expr(Parser(a).parse(), parse_type(p["type"]), T, port)
                    for a, p in zip(ex["args"], spec["params"])]
        rt = parse_type(spec["returns"])
        if "fails_with" in ex:
            expect = {"kind": "precondition"}
        elif ov_exp is not None:
            expect = ov_exp
        else:
            node = Parser(ex["expected"]).parse()
            if rt[0] == "Result":
                if node[0] == "call" and node[1] == "Err":
                    expect = {"kind": "raises", "message": go_expr(node[2][0], ("Str", []), T, port)}
                else:
                    expect = {"kind": "returns", "value": go_expr(node[2][0], rt[1][0], T, port)}
            else:
                expect = {"kind": "returns", "value": go_expr(node, rt, T, port)}
        examples.append({"call": call, "args": args, "expect": expect, "display": display(call, args, expect)})
    out = {"id": task["id"], "title": port.get("title", task["title"]), "difficulty": task["difficulty"],
           "tier": task.get("tier", 1), "description": port["description"].strip(),
           "signatures": port["sigs"],
           "functions": [{"name": n, "nparams": len(ps), "params": ps, "returns_error": errs}
                         for n, (ps, errs) in info.items()],
           "has_types": bool(T.records or T.enums), "examples": examples}
    for key in ("files", "shown_files", "env"):
        if key in task:
            out[key] = task[key]
    if port.get("forbidden"):
        out["forbidden"] = port["forbidden"]
    out["spared"] = port.get("spared", [])
    return out


def main(argv):
    lo, hi = 1, 999
    if len(argv) > 1:
        lo, hi = (int(x) for x in argv[1].split("-"))
    ports = load_ports()
    os.makedirs(os.path.join(MULTI, "gotasks"), exist_ok=True)
    bad = n = 0
    for path in sorted(glob.glob(os.path.join(BENCH, "tasks", "*.json"))):
        task = json.load(open(path, encoding="utf-8"))
        tid = task["id"][:3]
        if not lo <= int(tid) <= hi:
            continue
        if tid not in ports:
            print(f"go: missing port {task['id']}")
            bad += 1
            continue
        try:
            t = build_one(task, ports[tid])
        except Exception as e:
            print(f"go: {task['id']}: {type(e).__name__}: {e}")
            bad += 1
            continue
        with open(os.path.join(MULTI, "gotasks", task["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(t, f, indent=2, ensure_ascii=False)
        n += 1
    print(f"go: built {n} tasks")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
