from dataclasses import dataclass


@dataclass
class Member:
    key: str
    value: "Json"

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
    items: "list[Json]"

@dataclass
class Obj:
    members: list[Member]

Json = Null | Bool | Num | Text | Arr | Obj


def _quote(s):
    out = ['"']
    for c in s:
        if c == '"':
            out.append('\\"')
        elif c == "\\":
            out.append("\\\\")
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif ord(c) < 32:
            out.append("\\u00%02x" % ord(c))
        else:
            out.append(c)
    out.append('"')
    return "".join(out)


def _pp(j, d):
    if isinstance(j, Null):
        return "null"
    if isinstance(j, Bool):
        return "true" if j.value else "false"
    if isinstance(j, Num):
        return str(j.value)
    if isinstance(j, Text):
        return _quote(j.value)
    ind, close = "  " * (d + 1), "  " * d
    if isinstance(j, Arr):
        if not j.items:
            return "[]"
        return "[\n" + ",\n".join(ind + _pp(x, d + 1) for x in j.items) + "\n" + close + "]"
    if not j.members:
        return "{}"
    return "{\n" + ",\n".join(ind + _quote(m.key) + ": " + _pp(m.value, d + 1) for m in j.members) + "\n" + close + "}"


def pretty(j: Json) -> str:
    return _pp(j, 0)
