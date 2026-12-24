HEX = "0123456789abcdefABCDEF"


def decode(s: str, offset: int) -> str:
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "+":
            out.append(" ")
            i += 1
        elif c == "%":
            ok = i + 3 <= len(s)
            if ok and s[i + 1] in HEX and s[i + 2] in HEX and 32 <= int(s[i + 1:i + 3], 16) <= 126:
                out.append(chr(int(s[i + 1:i + 3], 16)))
                i += 3
            else:
                raise ValueError(f"bad escape at {offset + i}")
        else:
            out.append(c)
            i += 1
    return "".join(out)


def parse_query(text: str) -> dict[str, str]:
    res = {}
    pos = 0
    for piece in text.split("&"):
        start = pos
        pos += len(piece) + 1
        if piece == "":
            continue
        eq = piece.find("=")
        if eq < 0:
            key, val = decode(piece, start), ""
        else:
            key = decode(piece[:eq], start)
            val = decode(piece[eq + 1:], start + eq + 1)
        if key == "":
            raise ValueError("empty key")
        res[key] = val
    return res
