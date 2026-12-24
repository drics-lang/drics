import re
from collections import OrderedDict


def lru(capacity: int, ops: list[str]) -> list[int]:
    assert capacity > 0
    cache, out = OrderedDict(), []

    def num(w, n):
        if not re.fullmatch(r"[+-]?[0-9]+", w):
            raise ValueError(f"op {n}: bad number: {w}")
        return int(w)

    for n, op in enumerate(ops, 1):
        ws = op.split()
        if not ws:
            raise ValueError(f"op {n}: empty op")
        if ws[0] not in ("put", "get"):
            raise ValueError(f"op {n}: unknown command: {ws[0]}")
        if len(ws) != (3 if ws[0] == "put" else 2):
            raise ValueError(f"op {n}: wrong number of arguments")
        k = num(ws[1], n)
        if ws[0] == "put":
            v = num(ws[2], n)
            cache[k] = v
            cache.move_to_end(k)
            if len(cache) > capacity:
                cache.popitem(last=False)
        else:
            if k in cache:
                cache.move_to_end(k)
                out.append(cache[k])
            else:
                out.append(-1)
    return out
