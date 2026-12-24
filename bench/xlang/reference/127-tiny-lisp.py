from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Atom:
    name: str


@dataclass
class Num:
    value: int


@dataclass
class Items:
    items: list[Sexp]


Sexp = Atom | Num | Items


def _is_int(tok):
    body = tok[1:] if tok.startswith("-") else tok
    return body != "" and all("0" <= c <= "9" for c in body)


def _tokens(src):
    toks, cur = [], ""
    for c in src:
        if c in " \t\n" or c in "()":
            if cur:
                toks.append(cur)
                cur = ""
            if c in "()":
                toks.append(c)
        else:
            cur += c
    if cur:
        toks.append(cur)
    return toks


def parse_sexp(src: str) -> Sexp:
    toks = _tokens(src)
    if not toks:
        raise ValueError("empty input")
    pos = 0

    def expr():
        nonlocal pos
        if pos >= len(toks):
            raise ValueError("unclosed (")
        t = toks[pos]
        pos += 1
        if t == ")":
            raise ValueError("unexpected )")
        if t == "(":
            items = []
            while True:
                if pos >= len(toks):
                    raise ValueError("unclosed (")
                if toks[pos] == ")":
                    pos += 1
                    return Items(items)
                items.append(expr())
        if _is_int(t):
            return Num(int(t))
        return Atom(t)

    e = expr()
    if pos != len(toks):
        raise ValueError("trailing input")
    return e


def _trunc_div(a, b):
    q = abs(a) // abs(b)
    return q if (a >= 0) == (b >= 0) else -q


def eval_sexp(e: Sexp, env: dict[str, int]) -> int:
    if isinstance(e, Num):
        return e.value
    if isinstance(e, Atom):
        if e.name not in env:
            raise ValueError(f"unbound {e.name}")
        return env[e.name]
    if not e.items:
        raise ValueError("empty list")
    head, args = e.items[0], e.items[1:]
    if not isinstance(head, Atom):
        raise ValueError("bad operator")
    op = head.name
    if op == "let":
        if len(args) != 2 or not isinstance(args[0], Items):
            raise ValueError("bad let")
        for b in args[0].items:
            if not (isinstance(b, Items) and len(b.items) == 2 and isinstance(b.items[0], Atom)):
                raise ValueError("bad let")
        env2 = dict(env)
        for b in args[0].items:
            env2[b.items[0].name] = eval_sexp(b.items[1], env2)
        return eval_sexp(args[1], env2)
    if op == "if":
        if len(args) != 3:
            raise ValueError("bad arity for if")
        return eval_sexp(args[1] if eval_sexp(args[0], env) != 0 else args[2], env)
    if op not in ("+", "*", "-", "/", "<", "="):
        raise ValueError(f"unknown operator {op}")
    if op == "-" and len(args) < 1 or op in ("/", "<", "=") and len(args) != 2:
        raise ValueError(f"bad arity for {op}")
    vals = [eval_sexp(a, env) for a in args]
    if op == "+":
        return sum(vals)
    if op == "*":
        r = 1
        for v in vals:
            r *= v
        return r
    if op == "-":
        if len(vals) == 1:
            return -vals[0]
        r = vals[0]
        for v in vals[1:]:
            r -= v
        return r
    if op == "/":
        if vals[1] == 0:
            raise ValueError("division by zero")
        return _trunc_div(vals[0], vals[1])
    if op == "<":
        return 1 if vals[0] < vals[1] else 0
    return 1 if vals[0] == vals[1] else 0


def run_lisp(src: str) -> int:
    return eval_sexp(parse_sexp(src), {})
