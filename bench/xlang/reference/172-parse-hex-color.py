from dataclasses import dataclass


@dataclass
class Rgb:
    r: int
    g: int
    b: int


HEX = "0123456789abcdefABCDEF"


def parse_hex_color(s: str) -> Rgb:
    t = s.strip(" ")
    if not t.startswith("#"):
        raise ValueError("missing #")
    d = t[1:]
    if len(d) not in (3, 6):
        raise ValueError("bad length")
    for c in d:
        if c not in HEX:
            raise ValueError(f"bad digit {c}")
    if len(d) == 3:
        d = "".join(c + c for c in d)
    return Rgb(int(d[0:2], 16), int(d[2:4], 16), int(d[4:6], 16))
