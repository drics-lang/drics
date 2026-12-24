from __future__ import annotations
from dataclasses import dataclass


@dataclass
class Member:
    key: str
    value: Json


@dataclass
class JNull:
    pass


@dataclass
class JBool:
    value: bool


@dataclass
class JNum:
    value: int


@dataclass
class JStr:
    value: str


@dataclass
class JArr:
    items: list[Json]


@dataclass
class JObj:
    members: list[Member]


Json = JNull | JBool | JNum | JStr | JArr | JObj

WS = " \t\n\r"
ESC = {'"': '"', "\\": "\\", "/": "/", "b": "\b", "f": "\f", "n": "\n", "r": "\r", "t": "\t"}
HEX = "0123456789abcdefABCDEF"


def parse_json(src: str) -> Json:
    s = src
    pos = 0

    def ws():
        nonlocal pos
        while pos < len(s) and s[pos] in WS:
            pos += 1

    def need():
        if pos >= len(s):
            raise ValueError("unexpected end")
        return s[pos]

    def lit(word, v):
        nonlocal pos
        for c in word:
            if need() != c:
                raise ValueError(f"unexpected character at {pos}")
            pos += 1
        return v

    def number():
        nonlocal pos
        start = pos
        if s[pos] == "-":
            pos += 1
            c = need()
            if not ("0" <= c <= "9"):
                raise ValueError(f"bad number at {start}")
        d0 = pos
        while pos < len(s) and "0" <= s[pos] <= "9":
            pos += 1
        if s[d0] == "0" and pos - d0 > 1:
            raise ValueError(f"bad number at {start}")
        if pos < len(s) and s[pos] in ".eE":
            raise ValueError(f"bad number at {start}")
        return JNum(int(s[start:pos]))

    def string():
        nonlocal pos
        pos += 1
        out = []
        while True:
            c = need()
            if c == '"':
                pos += 1
                return "".join(out)
            if ord(c) < 32:
                raise ValueError(f"control character at {pos}")
            if c != "\\":
                out.append(c)
                pos += 1
                continue
            b = pos
            pos += 1
            e = need()
            if e in ESC:
                out.append(ESC[e])
                pos += 1
            elif e == "u":
                pos += 1
                code = 0
                for _ in range(4):
                    h = need()
                    if h not in HEX:
                        raise ValueError(f"bad escape at {b}")
                    code = code * 16 + int(h, 16)
                    pos += 1
                if 0xD800 <= code <= 0xDFFF:
                    raise ValueError(f"bad escape at {b}")
                out.append(chr(code))
            else:
                raise ValueError(f"bad escape at {b}")

    def value():
        nonlocal pos
        ws()
        c = need()
        if c == "n":
            return lit("null", JNull())
        if c == "t":
            return lit("true", JBool(True))
        if c == "f":
            return lit("false", JBool(False))
        if c == "-" or "0" <= c <= "9":
            return number()
        if c == '"':
            return JStr(string())
        if c == "[":
            pos += 1
            items = []
            ws()
            if need() == "]":
                pos += 1
                return JArr(items)
            while True:
                items.append(value())
                ws()
                c = need()
                pos += 1
                if c == "]":
                    return JArr(items)
                if c != ",":
                    raise ValueError(f"unexpected character at {pos - 1}")
        if c == "{":
            pos += 1
            members = []
            keys = set()
            ws()
            if need() == "}":
                pos += 1
                return JObj(members)
            while True:
                ws()
                if need() != '"':
                    raise ValueError(f"unexpected character at {pos}")
                k = string()
                if k in keys:
                    raise ValueError(f"duplicate key {k}")
                keys.add(k)
                ws()
                if need() != ":":
                    raise ValueError(f"unexpected character at {pos}")
                pos += 1
                members.append(Member(k, value()))
                ws()
                c = need()
                pos += 1
                if c == "}":
                    return JObj(members)
                if c != ",":
                    raise ValueError(f"unexpected character at {pos - 1}")
        raise ValueError(f"unexpected character at {pos}")

    v = value()
    ws()
    if pos < len(s):
        raise ValueError(f"trailing data at {pos}")
    return v


def _quote(t):
    out = ['"']
    for c in t:
        if c == '"':
            out.append('\\"')
        elif c == "\\":
            out.append("\\\\")
        elif c == "\n":
            out.append("\\n")
        elif c == "\r":
            out.append("\\r")
        elif c == "\t":
            out.append("\\t")
        elif c == "\b":
            out.append("\\b")
        elif c == "\f":
            out.append("\\f")
        elif ord(c) < 32:
            out.append("\\u%04x" % ord(c))
        else:
            out.append(c)
    out.append('"')
    return "".join(out)


def stringify(j: Json) -> str:
    if isinstance(j, JNull):
        return "null"
    if isinstance(j, JBool):
        return "true" if j.value else "false"
    if isinstance(j, JNum):
        return str(j.value)
    if isinstance(j, JStr):
        return _quote(j.value)
    if isinstance(j, JArr):
        return "[" + ",".join(stringify(x) for x in j.items) + "]"
    return "{" + ",".join(_quote(m.key) + ":" + stringify(m.value) for m in j.members) + "}"


def json_normalize(src: str) -> str:
    return stringify(parse_json(src))
