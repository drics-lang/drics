from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Lit:
    value: int


@dataclass
class Name:
    name: str


@dataclass
class Neg:
    inner: Expr


@dataclass
class Bin:
    op: str
    left: Expr
    right: Expr


Expr = Lit | Name | Neg | Bin


@dataclass
class Define:
    name: str
    expr: Expr


@dataclass
class Assign:
    name: str
    expr: Expr


@dataclass
class Show:
    expr: Expr


@dataclass
class Blank:
    pass


Stmt = Define | Assign | Show | Blank

KEYWORDS = ("let", "print")


class _Syntax(Exception):
    pass


def _tokens(line):
    toks, i = [], 0
    while i < len(line):
        c = line[i]
        if c == " ":
            i += 1
        elif c in "+-*/%()=":
            toks.append(c)
            i += 1
        elif "0" <= c <= "9":
            j = i
            while j < len(line) and "0" <= line[j] <= "9":
                j += 1
            toks.append(line[i:j])
            i = j
        elif "a" <= c <= "z":
            j = i
            while j < len(line) and ("a" <= line[j] <= "z" or "0" <= line[j] <= "9" or line[j] == "_"):
                j += 1
            toks.append(line[i:j])
            i = j
        else:
            raise _Syntax()
    return toks


def _is_name(t):
    return t is not None and "a" <= t[0] <= "z" and t not in KEYWORDS


def _expr(toks, pos):
    def peek():
        return toks[pos] if pos < len(toks) else None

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
        while peek() in ("*", "/", "%"):
            op = toks[pos]
            pos += 1
            e = Bin(op, e, unary())
        return e

    def unary():
        nonlocal pos
        t = peek()
        if t == "-":
            pos += 1
            return Neg(unary())
        if t == "(":
            pos += 1
            e = add()
            if peek() != ")":
                raise _Syntax()
            pos += 1
            return e
        if t is not None and "0" <= t[0] <= "9":
            pos += 1
            return Lit(int(t))
        if _is_name(t):
            pos += 1
            return Name(t)
        raise _Syntax()

    e = add()
    if pos != len(toks):
        raise _Syntax()
    return e


def parse_line(line: str) -> Stmt:
    k = line.find("#")
    if k >= 0:
        line = line[:k]
    try:
        t = _tokens(line)
        if not t:
            return Blank()
        if t[0] == "let":
            if len(t) < 3 or not _is_name(t[1]) or t[2] != "=":
                raise _Syntax()
            return Define(t[1], _expr(t, 3))
        if t[0] == "print":
            return Show(_expr(t, 1))
        if _is_name(t[0]) and len(t) >= 2 and t[1] == "=":
            return Assign(t[0], _expr(t, 2))
        raise _Syntax()
    except _Syntax:
        raise ValueError("syntax error")


def _trunc(a, b):
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def _eval(e, env, n):
    if isinstance(e, Lit):
        return e.value
    if isinstance(e, Name):
        if e.name not in env:
            raise ValueError(f"line {n}: undefined {e.name}")
        return env[e.name]
    if isinstance(e, Neg):
        return -_eval(e.inner, env, n)
    a = _eval(e.left, env, n)
    b = _eval(e.right, env, n)
    if e.op == "+":
        return a + b
    if e.op == "-":
        return a - b
    if e.op == "*":
        return a * b
    if b == 0:
        raise ValueError(f"line {n}: division by zero")
    q = _trunc(a, b)
    return q if e.op == "/" else a - q * b


def run_program(src: str) -> list[int]:
    stmts = []
    for n, line in enumerate(src.split("\n"), 1):
        try:
            stmts.append(parse_line(line))
        except ValueError:
            raise ValueError(f"line {n}: syntax error")
    env, out = {}, []
    for n, s in enumerate(stmts, 1):
        if isinstance(s, Define):
            v = _eval(s.expr, env, n)
            if s.name in env:
                raise ValueError(f"line {n}: {s.name} already defined")
            env[s.name] = v
        elif isinstance(s, Assign):
            v = _eval(s.expr, env, n)
            if s.name not in env:
                raise ValueError(f"line {n}: assignment to undefined {s.name}")
            env[s.name] = v
        elif isinstance(s, Show):
            out.append(_eval(s.expr, env, n))
    return out
