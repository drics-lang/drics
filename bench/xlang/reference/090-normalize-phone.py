def normalize_phone(text: str) -> str:
    digits = []
    for i, c in enumerate(text):
        if "0" <= c <= "9":
            digits.append(c)
        elif c in " -.()":
            pass
        elif c == "+" and i == 0:
            pass
        else:
            raise ValueError("bad character")
    d = "".join(digits)
    if text.startswith("+"):
        if 8 <= len(d) <= 15:
            return "+" + d
    elif len(d) == 10:
        return "+1" + d
    elif len(d) == 11 and d[0] == "1":
        return "+" + d
    raise ValueError("bad length")
