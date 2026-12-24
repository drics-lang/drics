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


# Character translation table for JSON string escaping.
_ESCAPE_TABLE = {c: "\\u%04x" % c for c in range(32)}
_ESCAPE_TABLE.update({
    ord('"'): '\\"',
    ord("\\"): "\\\\",
    ord("\n"): "\\n",
    ord("\t"): "\\t",
})


def _quote(s: str) -> str:
    return '"' + s.translate(_ESCAPE_TABLE) + '"'


def pretty(j: Json) -> str:
    # Iterative rendering: the stack holds either literal strings (output
    # verbatim) or (value, depth) tuples (to be rendered).
    out: list[str] = []
    stack: list = [(j, 0)]
    while stack:
        task = stack.pop()
        if isinstance(task, str):
            out.append(task)
            continue
        v, d = task
        if isinstance(v, Null):
            out.append("null")
        elif isinstance(v, Bool):
            out.append("true" if v.value else "false")
        elif isinstance(v, Num):
            out.append(str(v.value))
        elif isinstance(v, Text):
            out.append(_quote(v.value))
        elif isinstance(v, Arr):
            if not v.items:
                out.append("[]")
            else:
                ind = " " * (2 * (d + 1))
                parts: list = ["[\n"]
                last = len(v.items) - 1
                for i, item in enumerate(v.items):
                    parts.append(ind)
                    parts.append((item, d + 1))
                    if i < last:
                        parts.append(",\n")
                parts.append("\n" + " " * (2 * d) + "]")
                stack.extend(reversed(parts))
        elif isinstance(v, Obj):
            if not v.members:
                out.append("{}")
            else:
                ind = " " * (2 * (d + 1))
                parts = ["{\n"]
                last = len(v.members) - 1
                for i, m in enumerate(v.members):
                    parts.append(ind + _quote(m.key) + ": ")
                    parts.append((m.value, d + 1))
                    if i < last:
                        parts.append(",\n")
                parts.append("\n" + " " * (2 * d) + "}")
                stack.extend(reversed(parts))
        else:
            raise TypeError(f"not a JSON value: {v!r}")
    return "".join(out)


if __name__ == "__main__":
    assert pretty(Obj([Member(key="a", value=Arr([Num(1), Obj([])]))])) == \
        '{\n  "a": [\n    1,\n    {}\n  ]\n}'
    assert pretty(Obj([
        Member(key='name', value=Text('Drics')),
        Member(key='version', value=Num(3)),
        Member(key='tags', value=Arr([Text('fast'), Text('safe')])),
        Member(key='meta', value=Obj([])),
    ])) == '{\n  "name": "Drics",\n  "version": 3,\n  "tags": [\n    "fast",\n    "safe"\n  ],\n  "meta": {}\n}'
    assert pretty(Arr([Num(1), Arr([]), Arr([Bool(True), Null()])])) == \
        '[\n  1,\n  [],\n  [\n    true,\n    null\n  ]\n]'
    assert pretty(Text('say "hi"\n\tok\\')) == '"say \\"hi\\"\\n\\tok\\\\"'
    assert pretty(Text('\r\x7f')) == '"\\u000d\x7f"'
    print("all tests passed")
