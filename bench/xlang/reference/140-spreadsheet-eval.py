from __future__ import annotations
from collections import deque
from dataclasses import dataclass


@dataclass
class Num:
    value: int


@dataclass
class Ref:
    cell: str


@dataclass
class Sum:
    first: str
    last: str


@dataclass
class Neg:
    inner: Formula


@dataclass
class Bin:
    op: str
    left: Formula
    right: Formula


Formula = Num | Ref | Sum | Neg | Bin


class _Syntax(Exception):
    pass


def _cell_name(t):
    return (len(t) in (2, 3) and "A" <= t[0] <= "Z" and "1" <= t[1] <= "9"
            and all("0" <= c <= "9" for c in t[1:]))


def _tokens(src):
    toks, i = [], 0
    while i < len(src):
        c = src[i]
        if c == " ":
            i += 1
        elif c in "+-*/():":
            toks.append(c)
            i += 1
        elif "0" <= c <= "9" or "A" <= c <= "Z":
            j = i
            while j < len(src) and ("0" <= src[j] <= "9" or "A" <= src[j] <= "Z"):
                j += 1
            toks.append(src[i:j])
            i = j
        else:
            raise _Syntax()
    return toks


def parse_formula(src: str) -> Formula:
    try:
        toks = _tokens(src)
        pos = 0

        def peek():
            return toks[pos] if pos < len(toks) else None

        def expect(t):
            nonlocal pos
            if peek() != t:
                raise _Syntax()
            pos += 1

        def add():
            nonlocal pos
            e = mul()
            while peek() in ("+", "-"):
                op = toks[pos]
                pos += 1
                e = Bin(op, e, mul())
            return e

        def mul():
            nonlocal pos
            e = unary()
            while peek() in ("*", "/"):
                op = toks[pos]
                pos += 1
                e = Bin(op, e, unary())
            return e

        def cell():
            nonlocal pos
            t = peek()
            if t is None or not _cell_name(t):
                raise _Syntax()
            pos += 1
            return t

        def unary():
            nonlocal pos
            t = peek()
            if t == "-":
                pos += 1
                return Neg(unary())
            if t == "(":
                pos += 1
                e = add()
                expect(")")
                return e
            if t == "SUM":
                pos += 1
                expect("(")
                a = cell()
                expect(":")
                b = cell()
                expect(")")
                return Sum(a, b)
            if t is not None and "0" <= t[0] <= "9":
                if not all("0" <= c <= "9" for c in t) or len(t) > 15:
                    raise _Syntax()
                pos += 1
                return Num(int(t))
            return Ref(cell())

        e = add()
        if pos != len(toks):
            raise _Syntax()
        return e
    except _Syntax:
        raise ValueError("syntax error")


def _key(c):
    return (c[0], int(c[1:]))


def _range(a, b):
    c1, c2 = sorted((a[0], b[0]))
    r1, r2 = sorted((int(a[1:]), int(b[1:])))
    return [chr(c) + str(r) for c in range(ord(c1), ord(c2) + 1) for r in range(r1, r2 + 1)]


def _collect(f, out):
    if isinstance(f, Ref):
        out.add(f.cell)
    elif isinstance(f, Sum):
        out.update(_range(f.first, f.last))
    elif isinstance(f, Neg):
        _collect(f.inner, out)
    elif isinstance(f, Bin):
        _collect(f.left, out)
        _collect(f.right, out)


def refs_of(f: Formula) -> list[str]:
    s = set()
    _collect(f, s)
    return sorted(s, key=_key)


class _Fail(Exception):
    def __init__(self, code):
        self.code = code


def _eval(f, vals):
    if isinstance(f, Num):
        return f.value
    if isinstance(f, Ref):
        v = vals.get(f.cell, 0)
        if isinstance(v, str):
            raise _Fail(v)
        return v
    if isinstance(f, Sum):
        t = 0
        for c in sorted(_range(f.first, f.last), key=_key):
            v = vals.get(c, 0)
            if isinstance(v, str):
                raise _Fail(v)
            t += v
        return t
    if isinstance(f, Neg):
        return -_eval(f.inner, vals)
    a = _eval(f.left, vals)
    b = _eval(f.right, vals)
    if f.op == "+":
        return a + b
    if f.op == "-":
        return a - b
    if f.op == "*":
        return a * b
    if b == 0:
        raise _Fail("#DIV0")
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def _literal(s):
    body = s[1:] if s.startswith("-") else s
    return 1 <= len(body) <= 15 and all("0" <= c <= "9" for c in body)


def eval_sheet(cells: dict[str, str]) -> dict[str, str]:
    formulas = {}
    vals = {}
    for name, text in cells.items():
        if text.startswith("="):
            try:
                formulas[name] = parse_formula(text[1:])
            except ValueError:
                vals[name] = "#PARSE"
        elif _literal(text):
            vals[name] = int(text)
        else:
            vals[name] = "#PARSE"
    deps = {n: [d for d in refs_of(f) if d in cells] for n, f in formulas.items()}
    waiting = {n: len(ds) for n, ds in deps.items()}
    users = {}
    for n, ds in deps.items():
        for d in ds:
            users.setdefault(d, []).append(n)
    queue = deque(n for n in vals)
    queue.extend(n for n, k in waiting.items() if k == 0)
    while queue:
        n = queue.popleft()
        if n in formulas:
            try:
                vals[n] = _eval(formulas[n], vals)
            except _Fail as e:
                vals[n] = e.code
        for u in users.get(n, []):
            waiting[u] -= 1
            if waiting[u] == 0:
                queue.append(u)
    out = {}
    for n in cells:
        v = vals.get(n, "#CYCLE")
        out[n] = v if isinstance(v, str) else str(v)
    return out
