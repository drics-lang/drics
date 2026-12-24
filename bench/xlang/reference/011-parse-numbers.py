import re


def parse_numbers(text: str) -> list[int]:
    if text.strip(" ") == "":
        return []
    out = []
    for item in text.split(","):
        s = item.strip(" ")
        if not re.fullmatch(r"[+-]?[0-9]+", s) or not (-2**63 <= int(s) < 2**63):
            raise ValueError("invalid number: " + s)
        out.append(int(s))
    return out
