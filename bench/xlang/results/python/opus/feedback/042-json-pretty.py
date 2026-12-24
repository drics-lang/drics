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


_ESCAPES = {code: "\\u%04x" % code for code in range(32)}
_ESCAPES[ord('"')] = '\\"'
_ESCAPES[ord("\\")] = "\\\\"
_ESCAPES[ord("\n")] = "\\n"
_ESCAPES[ord("\t")] = "\\t"


def _quote(s: str) -> str:
    return '"' + s.translate(_ESCAPES) + '"'


def pretty(j: Json) -> str:
    # Iterative, with an explicit stack, so deep nesting cannot overflow
    # Python's recursion limit.
    out: list[str] = []
    stack: list[tuple] = []  # (iterator over children, closing bracket)
    cur = j
    while True:
        first = False  # True right after an opening bracket
        if isinstance(cur, Text):
            out.append(_quote(cur.value))
        elif isinstance(cur, Num):
            out.append(str(cur.value))
        elif isinstance(cur, Bool):
            out.append("true" if cur.value else "false")
        elif isinstance(cur, Null):
            out.append("null")
        elif isinstance(cur, Arr):
            if cur.items:
                out.append("[")
                stack.append((iter(cur.items), "]"))
                first = True
            else:
                out.append("[]")
        elif isinstance(cur, Obj):
            if cur.members:
                out.append("{")
                stack.append((iter(cur.members), "}"))
                first = True
            else:
                out.append("{}")
        else:
            raise TypeError("not a Json value: %r" % type(cur))

        # Find the next value to print, closing finished containers.
        while stack:
            children, closing = stack[-1]
            child = next(children, None)
            if child is None:
                stack.pop()
                out.append("\n" + "  " * len(stack) + closing)
                first = False
                continue
            out.append(("\n" if first else ",\n") + "  " * len(stack))
            if closing == "}":
                out.append(_quote(child.key) + ": ")
                cur = child.value
            else:
                cur = child
            break
        else:
            return "".join(out)


if __name__ == "__main__":
    assert pretty(Obj([Member("a", Arr([Num(1), Obj([])]))])) == (
        '{\n  "a": [\n    1,\n    {}\n  ]\n}'
    )
    assert pretty(Arr([Num(1), Arr([]), Arr([Bool(True), Null()])])) == (
        "[\n  1,\n  [],\n  [\n    true,\n    null\n  ]\n]"
    )
    assert pretty(Text('say "hi"\n\tok\\')) == '"say \\"hi\\"\\n\\tok\\\\"'
    assert pretty(Text("\r\x7f\u00e9")) == '"\\u000d\x7f\u00e9"'
    deep = Arr([])
    for _ in range(3000):
        deep = Arr([deep])
    assert pretty(deep).count("[") == 3001
    print("ok")
