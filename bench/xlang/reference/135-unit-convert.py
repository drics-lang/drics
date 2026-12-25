from dataclasses import dataclass
from enum import Enum, auto


class Dim(Enum):
    LENGTH = auto()
    MASS = auto()
    TIME = auto()


@dataclass
class UnitInfo:
    dim: Dim
    scale: int


TABLE = {"mm": (Dim.LENGTH, 1), "cm": (Dim.LENGTH, 10), "m": (Dim.LENGTH, 1000), "km": (Dim.LENGTH, 1000000),
         "mg": (Dim.MASS, 1), "g": (Dim.MASS, 1000), "kg": (Dim.MASS, 1000000),
         "s": (Dim.TIME, 1), "min": (Dim.TIME, 60), "h": (Dim.TIME, 3600), "day": (Dim.TIME, 86400)}


def unit_info(name: str) -> UnitInfo | None:
    if name not in TABLE:
        return None
    d, s = TABLE[name]
    return UnitInfo(d, s)


def _gcd(a, b):
    while b:
        a, b = b, a % b
    return a


def format_ratio(num: int, den: int) -> str:
    if den < 0:
        num, den = -num, -den
    g = _gcd(abs(num), den)
    num //= g
    den //= g
    return str(num) if den == 1 else f"{num}/{den}"


def convert(src: str) -> str:
    words = [w for w in src.split(" ") if w != ""]
    pos = 0
    first = None
    total = 0
    sign = 1

    def take():
        nonlocal pos
        if pos >= len(words):
            raise ValueError("syntax error")
        pos += 1
        return words[pos - 1]

    def unit():
        nonlocal first
        w = take()
        u = unit_info(w)
        if u is None:
            raise ValueError(f"unknown unit {w}")
        if first is None:
            first = (w, u)
        elif u.dim != first[1].dim:
            raise ValueError(f"incompatible units {first[0]} and {w}")
        return u

    while True:
        n = take()
        if not (1 <= len(n) <= 9 and all("0" <= c <= "9" for c in n)):
            raise ValueError("syntax error")
        u = unit()
        total += sign * int(n) * u.scale
        op = take()
        if op == "+":
            sign = 1
        elif op == "-":
            sign = -1
        elif op == "in":
            break
        else:
            raise ValueError("syntax error")
    target_word = words[pos] if pos < len(words) else None
    target = unit()
    if pos != len(words):
        raise ValueError("syntax error")
    return f"{format_ratio(total, target.scale)} {target_word}"
