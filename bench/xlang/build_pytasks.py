#!/usr/bin/env python3
"""Build bench/xlang/pytasks/*.json from bench/tasks/*.json and the hand-written ports in ports/.

    python3 -I bench/xlang/build_pytasks.py

The examples' Drics source (`args`, `expected`) is translated to Python source mechanically for
literals: Int, Float, Str, Bool, lists, records (`T { f: v }` -> `T(f=v)`), enum variants
(`Num(1)` -> `Num(1)`; unit variants through the port's `names`), Map-building blocks, `+` and
`.repeat(n)`. `Ok(x)` -> returns x, `Err(m)` -> raises ValueError(m), `Some(x)` -> x, `None` -> None,
`fails_with: R001` -> raises AssertionError. Function literals and loop-building blocks are written
by hand in the port (`args` / `expected` overrides), and checked by the reference solutions.
"""

import ast
import glob
import importlib.util
import json
import os
import re
import sys

XLANG = os.path.dirname(os.path.abspath(__file__))
BENCH = os.path.dirname(XLANG)


def load_ports():
    ports = {}
    for path in sorted(glob.glob(os.path.join(XLANG, "ports", "p*.py"))):
        spec = importlib.util.spec_from_file_location(os.path.basename(path)[:-3], path)
        m = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(m)
        ports.update(m.PORTS)
    return ports


# ---------------------------------------------------------------- Drics expression translator

TOKEN = re.compile(r'\s*(?:(?P<str>"(?:\\.|[^"\\])*")|(?P<num>\d+\.\d+|\d+)|(?P<id>[A-Za-z_][A-Za-z0-9_]*)'
                   r'|(?P<p>[\[\](){},:.+\-*=;<>]))')
ESC = {"n": "\n", "t": "\t", '"': '"', "\\": "\\", "$": "$", "{": "{", "}": "}"}


def unescape(lit):
    body, out, i = lit[1:-1], [], 0
    while i < len(body):
        c = body[i]
        if c == "\\":
            out.append(ESC[body[i + 1]])
            i += 2
            continue
        if c == "$" and body.startswith("${", i):
            raise ValueError("interpolation in example: needs a manual port")
        out.append(c)
        i += 1
    return "".join(out)


def tokenize(s):
    toks, i = [], 0
    while i < len(s):
        if s[i:].strip() == "":
            break
        m = TOKEN.match(s, i)
        if not m:
            raise ValueError(f"cannot tokenize at {s[i:i + 20]!r}")
        kind = m.lastgroup
        toks.append((kind, m.group(kind)))
        i = m.end()
    return toks


class Parser:
    def __init__(self, s):
        self.t, self.i = tokenize(s), 0

    def peek(self, k=0):
        return self.t[self.i + k] if self.i + k < len(self.t) else (None, None)

    def eat(self, v=None):
        tok = self.peek()
        if v is not None and tok[1] != v:
            raise ValueError(f"expected {v!r}, found {tok[1]!r}")
        self.i += 1
        return tok

    def parse(self):
        e = self.expr()
        if self.i != len(self.t):
            raise ValueError(f"trailing tokens at {self.peek()}")
        return e

    def expr(self):
        e = self.unary()
        while self.peek()[1] == "+":
            self.eat()
            e = ("add", e, self.unary())
        return e

    def unary(self):
        if self.peek()[1] == "-":
            self.eat()
            return ("neg", self.postfix())
        return self.postfix()

    def postfix(self):
        e = self.primary()
        while self.peek()[1] == ".":
            self.eat()
            name = self.eat()[1]
            if name != "repeat":
                raise ValueError(f"method .{name}: needs a manual port")
            self.eat("(")
            n = self.expr()
            self.eat(")")
            e = ("rep", e, n)
        return e

    def primary(self):
        kind, v = self.eat()
        if kind == "str":
            return ("lit", unescape(v))
        if kind == "num":
            return ("lit", float(v) if "." in v else int(v))
        if v == "[":
            items = []
            while self.peek()[1] != "]":
                items.append(self.expr())
                if self.peek()[1] == ",":
                    self.eat()
            self.eat("]")
            return ("list", items)
        if v == "(":
            e = self.expr()
            self.eat(")")
            return e
        if v == "{":
            return self.map_block()
        if kind == "id":
            if v in ("true", "false"):
                return ("lit", v == "true")
            if v in ("fn", "let", "for", "range", "if"):
                raise ValueError(f"`{v}`: needs a manual port")
            if self.peek()[1] == "(":
                self.eat()
                args = []
                while self.peek()[1] != ")":
                    args.append(self.expr())
                    if self.peek()[1] == ",":
                        self.eat()
                self.eat(")")
                return ("call", v, args)
            if self.peek()[1] == "{" and v[0].isupper():
                self.eat()
                fields = []
                while self.peek()[1] != "}":
                    f = self.eat()[1]
                    self.eat(":")
                    fields.append((f, self.expr()))
                    if self.peek()[1] == ",":
                        self.eat()
                self.eat("}")
                return ("rec", v, fields)
            return ("name", v)
        raise ValueError(f"unexpected token {v!r}")

    def map_block(self):
        # { let mut m: Map<K, V> = Map(); m[K] = V; ... m }
        self.eat("let")
        self.eat("mut")
        var = self.eat()[1]
        while self.peek()[1] != "=":
            self.eat()
        self.eat("=")
        self.eat("Map")
        self.eat("(")
        self.eat(")")
        self.eat(";")
        pairs = []
        while self.peek()[1] == var and self.peek(1)[1] == "[":
            self.eat()
            self.eat("[")
            k = self.expr()
            self.eat("]")
            self.eat("=")
            pairs.append((k, self.expr()))
            self.eat(";")
        self.eat(var)
        self.eat("}")
        return ("map", pairs)


def to_py(node, port):
    kind = node[0]
    if kind == "lit":
        return repr(node[1])
    if kind == "neg":
        return "-" + to_py(node[1], port)
    if kind == "add":
        return f"{to_py(node[1], port)} + {to_py(node[2], port)}"
    if kind == "rep":
        return f"({to_py(node[1], port)} * {to_py(node[2], port)})"
    if kind == "list":
        return "[" + ", ".join(to_py(x, port) for x in node[1]) + "]"
    if kind == "map":
        return "{" + ", ".join(f"{to_py(k, port)}: {to_py(v, port)}" for k, v in node[1]) + "}"
    if kind == "rec":
        ren = port.get("fields", {})
        return node[1] + "(" + ", ".join(f"{ren.get(f, f)}={to_py(v, port)}" for f, v in node[2]) + ")"
    if kind == "call":
        name, args = node[1], node[2]
        if name in ("Some", "Ok"):
            return to_py(args[0], port)
        if name == "Map" and not args:
            return "{}"
        if name == "Err":
            raise ValueError("nested Err")
        return name + "(" + ", ".join(to_py(a, port) for a in args) + ")"
    if kind == "name":
        if node[1] == "None":
            return "None"
        return port.get("names", {}).get(node[1], node[1] + "()")
    raise ValueError(kind)


def translate_expected(src, port):
    node = Parser(src).parse()
    if node[0] == "call" and node[1] == "Err":
        return {"kind": "raises", "message": to_py(node[2][0], port)}
    return {"kind": "returns", "value": to_py(node, port)}


def display(call, args, expect):
    c = f"{call}({', '.join(args)})"
    if expect["kind"] == "returns":
        return f"{c} == {expect['value']}"
    if expect["kind"] == "raises":
        return f"{c}  # raises ValueError({expect['message']})"
    return f"{c}  # raises AssertionError: precondition broken"


def colon(sig):
    head, sep, comment = sig.partition("  #")
    return head.rstrip() + ":" + (sep + comment if sep else "")


def functions_of(sigs):
    out = []
    for s in sigs:
        fn = ast.parse(s.split("  #")[0].rstrip() + ":\n    ...").body[0]
        params = [a.arg for a in fn.args.args]
        out.append({"name": fn.name, "nparams": len(params), "params": params})
    return out


def build(task, port):
    main = task["function"]["name"]
    examples = []
    for k, ex in enumerate(task["examples"], 1):
        call = ex.get("call", main)
        ov_args = port.get("args", {}).get(k)
        ov_exp = port.get("expected", {}).get(k)
        args = ov_args if ov_args is not None else [to_py(Parser(a).parse(), port) for a in ex["args"]]
        if "fails_with" in ex:
            expect = {"kind": "precondition"}
        elif ov_exp is not None:
            expect = ov_exp
        else:
            expect = translate_expected(ex["expected"], port)
        examples.append({"call": call, "args": args, "expect": expect, "display": display(call, args, expect)})
    out = {"id": task["id"], "title": port.get("title", task["title"]), "difficulty": task["difficulty"],
           "tier": task.get("tier", 1), "description": port["description"].strip(),
           "signatures": [colon(s) for s in port["sigs"]], "functions": functions_of(port["sigs"]),
           "has_types": bool(task.get("types")), "examples": examples}
    for key in ("files", "shown_files", "env"):
        if key in task:
            out[key] = task[key]
    if port.get("forbidden"):
        out["forbidden"] = port["forbidden"]
    out["spared"] = port.get("spared", [])
    return out


def main():
    ports = load_ports()
    os.makedirs(os.path.join(XLANG, "pytasks"), exist_ok=True)
    bad = 0
    for path in sorted(glob.glob(os.path.join(BENCH, "tasks", "*.json"))):
        task = json.load(open(path, encoding="utf-8"))
        tid = task["id"][:3]
        if tid not in ports:
            print(f"missing port: {task['id']}")
            bad += 1
            continue
        try:
            pt = build(task, ports[tid])
        except Exception as e:
            print(f"{task['id']}: {e}")
            bad += 1
            continue
        with open(os.path.join(XLANG, "pytasks", task["id"] + ".json"), "w", encoding="utf-8") as f:
            json.dump(pt, f, indent=2, ensure_ascii=False)
    print(f"built {len(ports)} ports, {bad} problems")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
