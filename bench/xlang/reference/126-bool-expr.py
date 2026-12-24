from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Lit:
    value: bool


@dataclass
class Var:
    name: str


@dataclass
class Not:
    inner: Expr


@dataclass
class And:
    left: Expr
    right: Expr


@dataclass
class Or:
    left: Expr
    right: Expr


Expr = Lit | Var | Not | And | Or


def _tokens(src):
    toks, i = [], 0
    while i < len(src):
        c = src[i]
        if c == " ":
            i += 1
        elif c in "!&|()":
            toks.append(c)
            i += 1
        elif "a" <= c <= "z":
            j = i
            while j < len(src) and "a" <= src[j] <= "z":
                j += 1
            toks.append(src[i:j])
            i = j
        else:
            raise ValueError(f"bad character at {i}")
    return toks


def parse_bool(src: str) -> Expr:
    toks = _tokens(src)
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else None

    def or_():
        nonlocal pos
        e = and_()
        while peek() == "|":
            pos += 1
            e = Or(e, and_())
        return e

    def and_():
        nonlocal pos
        e = not_()
        while peek() == "&":
            pos += 1
            e = And(e, not_())
        return e

    def not_():
        nonlocal pos
        t = peek()
        if t == "!":
            pos += 1
            return Not(not_())
        if t == "(":
            pos += 1
            e = or_()
            if peek() != ")":
                raise ValueError("syntax error")
            pos += 1
            return e
        if t is None or t in "&|)":
            raise ValueError("syntax error")
        pos += 1
        if t == "true":
            return Lit(True)
        if t == "false":
            return Lit(False)
        return Var(t)

    e = or_()
    if pos != len(toks):
        raise ValueError("syntax error")
    return e


def eval_bool(e: Expr, env: dict[str, bool]) -> bool:
    if isinstance(e, Lit):
        return e.value
    if isinstance(e, Var):
        if e.name not in env:
            raise ValueError(f"unbound {e.name}")
        return env[e.name]
    if isinstance(e, Not):
        return not eval_bool(e.inner, env)
    if isinstance(e, And):
        return eval_bool(e.left, env) and eval_bool(e.right, env)
    return eval_bool(e.left, env) or eval_bool(e.right, env)


def _vars(e, out):
    if isinstance(e, Var):
        out.add(e.name)
    elif isinstance(e, Not):
        _vars(e.inner, out)
    elif isinstance(e, (And, Or)):
        _vars(e.left, out)
        _vars(e.right, out)


def truth_table(src: str) -> list[str]:
    e = parse_bool(src)
    names = set()
    _vars(e, names)
    names = sorted(names)
    rows = []
    for k in range(1 << len(names)):
        bits = [(k >> (len(names) - 1 - i)) & 1 for i in range(len(names))]
        env = {n: b == 1 for n, b in zip(names, bits)}
        r = eval_bool(e, env)
        rows.append(" ".join([str(b) for b in bits] + ["1" if r else "0"]))
    return rows
