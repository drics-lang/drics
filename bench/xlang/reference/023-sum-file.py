import re


def sum_file(path: str) -> int:
    try:
        with open(path) as f:
            text = f.read()
    except OSError:
        raise ValueError("cannot read file")
    total = 0
    for n, line in enumerate(text.split("\n"), 1):
        s = line.strip()
        if s == "":
            continue
        if not re.fullmatch(r"[+-]?[0-9]+", s):
            raise ValueError(f"line {n}: not a number")
        total += int(s)
    return total
