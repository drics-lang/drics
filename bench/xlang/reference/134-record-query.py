from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Emp:
    name: str
    dept: str
    age: int
    salary: int


@dataclass
class IntLit:
    value: int


@dataclass
class StrLit:
    value: str


Operand = IntLit | StrLit


@dataclass
class Cmp:
    field: str
    op: str
    operand: Operand


@dataclass
class Both:
    left: Cond
    right: Cond


@dataclass
class Either:
    left: Cond
    right: Cond


Cond = Cmp | Both | Either


@dataclass
class SortKey:
    field: str
    desc: bool


@dataclass
class Query:
    cond: Cond | None
    order: list[SortKey]
    limit: int | None


FIELDS = {"name": "s", "dept": "s", "age": "i", "salary": "i"}
OPS = ("=", "!=", "<", "<=", ">", ">=")


def _tokens(q):
    toks, i = [], 0
    while i < len(q):
        c = q[i]
        if c == " ":
            i += 1
        elif c == "'":
            j = q.find("'", i + 1)
            if j < 0:
                raise ValueError("unclosed string")
            toks.append(("str", q[i + 1:j]))
            i = j + 1
        elif c == ",":
            toks.append(("comma", ","))
            i += 1
        elif c in "<>=!":
            if q[i:i + 2] in ("<=", ">=", "!="):
                toks.append(("op", q[i:i + 2]))
                i += 2
            else:
                toks.append(("op", c))
                i += 1
        else:
            j = i
            while j < len(q) and q[j] not in " ',<>=!":
                j += 1
            toks.append(("word", q[i:j]))
            i = j
    return toks


def _int(w):
    body = w[1:] if w.startswith("-") else w
    return 1 <= len(body) <= 15 and all("0" <= c <= "9" for c in body)


def parse_query(q: str) -> Query:
    toks = _tokens(q)
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else (None, None)

    def is_word(w):
        return peek() == ("word", w)

    def syntax():
        return ValueError("syntax error")

    def fieldname():
        nonlocal pos
        k, w = peek()
        if k != "word":
            raise syntax()
        if w not in FIELDS:
            raise ValueError(f"unknown field {w}")
        pos += 1
        return w

    def cmp():
        nonlocal pos
        f = fieldname()
        k, op = peek()
        if k != "op" or op not in OPS:
            raise syntax()
        pos += 1
        k, v = peek()
        if k == "str":
            operand = StrLit(v)
        elif k == "word" and _int(v):
            operand = IntLit(int(v))
        else:
            raise syntax()
        pos += 1
        if (FIELDS[f] == "s") != isinstance(operand, StrLit):
            raise ValueError(f"type mismatch for {f}")
        return Cmp(f, op, operand)

    def conj():
        nonlocal pos
        c = cmp()
        while is_word("and"):
            pos += 1
            c = Both(c, cmp())
        return c

    def disj():
        nonlocal pos
        c = conj()
        while is_word("or"):
            pos += 1
            c = Either(c, conj())
        return c

    filt, keys, limit = None, [], None
    if is_word("where"):
        pos += 1
        filt = disj()
    if is_word("order"):
        pos += 1
        if not is_word("by"):
            raise syntax()
        pos += 1
        while True:
            f = fieldname()
            desc = False
            if is_word("asc") or is_word("desc"):
                desc = peek()[1] == "desc"
                pos += 1
            keys.append(SortKey(f, desc))
            if peek()[0] == "comma":
                pos += 1
                continue
            break
    if is_word("limit"):
        pos += 1
        k, w = peek()
        if k != "word" or not _int(w) or w.startswith("-"):
            raise syntax()
        pos += 1
        limit = int(w)
    if pos != len(toks):
        raise syntax()
    return Query(filt, keys, limit)


def row_matches(c: Cond, e: Emp) -> bool:
    if isinstance(c, Both):
        return row_matches(c.left, e) and row_matches(c.right, e)
    if isinstance(c, Either):
        return row_matches(c.left, e) or row_matches(c.right, e)
    a = getattr(e, c.field)
    b = c.operand.value
    return {"=": a == b, "!=": a != b, "<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b}[c.op]


def run_query(q: str, rows: list[Emp]) -> list[str]:
    qq = parse_query(q)
    out = [r for r in rows if qq.cond is None or row_matches(qq.cond, r)]
    for k in reversed(qq.order):
        out.sort(key=lambda r: getattr(r, k.field), reverse=k.desc)
    if qq.limit is not None:
        out = out[:qq.limit]
    return [r.name for r in out]
