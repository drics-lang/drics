import re


def column_total(csv: str, column: str) -> int:
    if csv.strip() == "":
        raise ValueError("empty input")
    lines = csv.split("\n")
    header = [h.strip() for h in lines[0].split(",")]
    if column not in header:
        raise ValueError("no column " + column)
    idx = header.index(column)
    total, row = 0, 0
    for line in lines[1:]:
        if line.strip() == "":
            continue
        row += 1
        cells = line.split(",")
        if idx >= len(cells):
            raise ValueError(f"row {row}: missing value")
        c = cells[idx].strip()
        if not re.fullmatch(r"[+-]?[0-9]+", c):
            raise ValueError(f"row {row}: not a number")
        total += int(c)
    return total
