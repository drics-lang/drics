from dataclasses import dataclass
from functools import cmp_to_key


@dataclass
class Version:
    major: int
    minor: int
    patch: int
    pre: str


PRE_CHARS = set("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-.")


def parse_version(text: str) -> Version:
    core, dash, pre = text.partition("-")
    parts = core.split(".")
    if len(parts) != 3:
        raise ValueError(f"expected major.minor.patch in {text}")
    for p in parts:
        if p == "" or any(not ("0" <= c <= "9") for c in p):
            raise ValueError(f"bad number in {text}")
    for p in parts:
        if len(p) > 1 and p[0] == "0":
            raise ValueError(f"leading zero in {text}")
    if dash:
        if any(i == "" for i in pre.split(".")) or any(c not in PRE_CHARS for c in pre):
            raise ValueError(f"bad pre-release in {text}")
    return Version(int(parts[0]), int(parts[1]), int(parts[2]), pre)


def is_num(s: str) -> bool:
    return s != "" and all("0" <= c <= "9" for c in s)


def cmp_ident(x: str, y: str) -> int:
    xn, yn = is_num(x), is_num(y)
    if xn and yn:
        a, b = int(x), int(y)
        return (a > b) - (a < b)
    if xn:
        return -1
    if yn:
        return 1
    return (x > y) - (x < y)


def compare(va: Version, vb: Version) -> int:
    ka, kb = (va.major, va.minor, va.patch), (vb.major, vb.minor, vb.patch)
    if ka != kb:
        return -1 if ka < kb else 1
    if va.pre == "" or vb.pre == "":
        return (va.pre == "") - (vb.pre == "")
    xs, ys = va.pre.split("."), vb.pre.split(".")
    for x, y in zip(xs, ys):
        c = cmp_ident(x, y)
        if c != 0:
            return c
    return (len(xs) > len(ys)) - (len(xs) < len(ys))


def sort_versions(texts: list[str]) -> list[Version]:
    vs = [parse_version(t) for t in texts]
    return sorted(vs, key=cmp_to_key(compare))
