from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Num:
    n: int


@dataclass
class Text:
    s: str


@dataclass
class Arr:
    items: list[Value]


@dataclass
class Obj:
    entries: dict[str, Value]


Value = Num | Text | Arr | Obj


def _index(seg: str) -> int | None:
    if seg == "" or any(c not in "0123456789" for c in seg):
        return None
    if len(seg) > 1 and seg[0] == "0":
        return None
    return int(seg)


def value_at(v: Value, path: str) -> Value | None:
    if path == "":
        return v
    cur = v
    for seg in path.split("."):
        if isinstance(cur, Obj):
            if seg not in cur.entries:
                return None
            cur = cur.entries[seg]
        elif isinstance(cur, Arr):
            i = _index(seg)
            if i is None or i >= len(cur.items):
                return None
            cur = cur.items[i]
        else:
            return None
    return cur

