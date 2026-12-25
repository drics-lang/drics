DIG = "0123456789abcdefghijklmnopqrstuvwxyz"


def convert_base(digits: str, from_base: int, to_base: int) -> str:
    assert 2 <= from_base <= 36 and 2 <= to_base <= 36
    neg = digits.startswith("-")
    body = digits[1:] if neg else digits
    if body == "":
        raise ValueError("empty")
    v = 0
    for c in body:
        k = DIG.find(c.lower()) if len(c.lower()) == 1 else -1
        if k < 0 or k >= from_base:
            raise ValueError(f"bad digit {c}")
        v = v * from_base + k
    if v == 0:
        return "0"
    out = []
    while v > 0:
        out.append(DIG[v % to_base])
        v //= to_base
    return ("-" if neg else "") + "".join(reversed(out))
