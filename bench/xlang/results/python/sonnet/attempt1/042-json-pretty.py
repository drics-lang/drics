from __future__ import annotations

from dataclasses import dataclass


@dataclass
class Member:
    key: str
    value: Json


@dataclass
class Null:
    pass


@dataclass
class Bool:
    value: bool


@dataclass
class Num:
    value: int


@dataclass
class Text:
    value: str


@dataclass
class Arr:
    items: list[Json]


@dataclass
class Obj:
    members: list[Member]


Json = Null | Bool | Num | Text | Arr | Obj


_ESCAPES = {code: f"\\u00{code:02x}" for code in range(32)}
_ESCAPES.update({
    ord('"'): '\\"',
    ord("\\"): "\\\\",
    ord("\n"): "\\n",
    ord("\t"): "\\t",
})


def _quote(s: str) -> str:
    return '"' + s.translate(_ESCAPES) + '"'


def pretty(j: Json) -> str:
    out: list[str] = []
    # An explicit stack avoids the recursion limit on deeply nested values.
    # Each entry is either literal text or a (value, depth) pair still to print.
    stack: list[str | tuple[Json, int]] = [(j, 0)]
    while stack:
        entry = stack.pop()
        if isinstance(entry, str):
            out.append(entry)
            continue
        value, depth = entry
        match value:
            case Null():
                out.append("null")
            case Bool(value=b):
                out.append("true" if b else "false")
            case Num(value=n):
                out.append(str(n))
            case Text(value=s):
                out.append(_quote(s))
            case Arr(items=items):
                if not items:
                    out.append("[]")
                    continue
                pad = "  " * (depth + 1)
                out.append("[\n")
                stack.append("\n" + "  " * depth + "]")
                for i in range(len(items) - 1, -1, -1):
                    stack.append((items[i], depth + 1))
                    stack.append(",\n" + pad if i else pad)
            case Obj(members=members):
                if not members:
                    out.append("{}")
                    continue
                pad = "  " * (depth + 1)
                out.append("{\n")
                stack.append("\n" + "  " * depth + "}")
                for i in range(len(members) - 1, -1, -1):
                    member = members[i]
                    stack.append((member.value, depth + 1))
                    prefix = ",\n" + pad if i else pad
                    stack.append(prefix + _quote(member.key) + ": ")
    return "".join(out)
