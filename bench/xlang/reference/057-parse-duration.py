UNITS = {"h": 3600, "m": 60, "s": 1}
ORDER = "hms"


def parse_duration(text: str) -> int:
    if text == "":
        raise ValueError("empty duration")
    total, digits, last = 0, "", -1
    for c in text:
        if "0" <= c <= "9":
            digits += c
        elif c in UNITS:
            if digits == "":
                raise ValueError("bad duration")
            k = ORDER.index(c)
            if k <= last:
                raise ValueError("unit out of order")
            last = k
            total += int(digits) * UNITS[c]
            digits = ""
        else:
            raise ValueError("bad duration")
    if digits:
        raise ValueError("missing unit")
    return total
