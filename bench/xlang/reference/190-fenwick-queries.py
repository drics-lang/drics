from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Add:
    index: int
    delta: int


@dataclass
class Assign:
    index: int
    value: int


@dataclass
class RangeSum:
    lo: int
    hi: int


Query = Add | Assign | RangeSum


def run_queries(n: int, queries: list[Query]) -> list[int]:
    tree = [0] * (n + 1)
    vals = [0] * n

    def add(i, d):
        i += 1
        while i <= n:
            tree[i] += d
            i += i & -i

    def pref(i):
        s = 0
        while i > 0:
            s += tree[i]
            i -= i & -i
        return s

    out = []
    for q, x in enumerate(queries):
        if isinstance(x, RangeSum):
            if not (0 <= x.lo < n and 0 <= x.hi < n):
                raise ValueError(f"bad index at {q}")
            if x.lo > x.hi:
                raise ValueError(f"bad range at {q}")
            out.append(pref(x.hi + 1) - pref(x.lo))
        else:
            if not 0 <= x.index < n:
                raise ValueError(f"bad index at {q}")
            d = x.delta if isinstance(x, Add) else x.value - vals[x.index]
            vals[x.index] += d
            add(x.index, d)
    return out
