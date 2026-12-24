from dataclasses import dataclass

HEX = "0123456789abcdefABCDEF"


@dataclass
class Pair:
    name: str
    value: str


@dataclass
class Request:
    method: str
    path: str
    query: list[Pair]
    version: str
    headers: list[Pair]
    body: str


def _decode(s):
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "+":
            out.append(" ")
            i += 1
        elif c == "%":
            if i + 2 < len(s) + 0 and s[i + 1] in HEX and s[i + 2] in HEX:
                code = int(s[i + 1:i + 3], 16)
                if 32 <= code <= 126:
                    out.append(chr(code))
                    i += 3
                    continue
            raise ValueError("bad escape in query")
        else:
            out.append(c)
            i += 1
    return "".join(out)


def parse_query(query: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for piece in query.split("&"):
        if piece == "":
            continue
        k, _, v = piece.partition("=")
        k = _decode(k)
        v = _decode(v)
        if k == "":
            raise ValueError("empty key in query")
        out[k] = v
    return out


def parse_request(text: str) -> Request:
    end = text.find("\r\n\r\n")
    if end < 0:
        raise ValueError("incomplete headers")
    lines = text[:end].split("\r\n")
    body = text[end + 4:]
    parts = lines[0].split(" ")
    if len(parts) != 3 or any(p == "" for p in parts):
        raise ValueError("bad request line")
    method, target, version = parts
    if not all("A" <= c <= "Z" for c in method):
        raise ValueError("bad method")
    if not target.startswith("/"):
        raise ValueError("bad target")
    path, q, qs = target.partition("?")
    query = parse_query(qs) if q else {}
    if version not in ("HTTP/1.0", "HTTP/1.1"):
        raise ValueError("bad version")
    headers: dict[str, str] = {}
    for n, ln in enumerate(lines[1:], 2):
        name, colon, val = ln.partition(":")
        ok = colon and name and all(c.isascii() and (c.isalnum() or c == "-") for c in name)
        if not ok:
            raise ValueError(f"bad header at line {n}")
        key = name.lower()
        val = val.strip(" \t")
        headers[key] = headers[key] + ", " + val if key in headers else val
    if version == "HTTP/1.1" and "host" not in headers:
        raise ValueError("missing host")
    if "content-length" in headers:
        cl = headers["content-length"]
        if not (1 <= len(cl) <= 9 and all("0" <= c <= "9" for c in cl)):
            raise ValueError("bad content-length")
        if len(body) < int(cl):
            raise ValueError("body too short")
        if len(body) > int(cl):
            raise ValueError("body too long")
    elif body:
        raise ValueError("body without content-length")
    pairs = lambda m: [Pair(k, m[k]) for k in sorted(m)]
    return Request(method, path, pairs(query), version, pairs(headers), body)
