import re

_INTEGER = re.compile(r"[+-]?[0-9]+")


def _to_int(text: str) -> int:
    """Convert a validated integer string of any length."""
    digits = text.lstrip("+-")
    value = 0
    # Convert in chunks to stay under Python's int-from-string digit limit.
    for start in range(0, len(digits), 500):
        chunk = digits[start:start + 500]
        value = value * 10 ** len(chunk) + int(chunk)
    return -value if text.startswith("-") else value


def column_total(csv: str, column: str) -> int:  # raises ValueError on error
    if not csv.strip(" "):
        raise ValueError("empty input")

    lines = csv.split("\n")
    header = [name.strip(" ") for name in lines[0].split(",")]
    if column not in header:
        raise ValueError("no column " + column)
    index = header.index(column)

    total = 0
    row = 0
    for line in lines[1:]:
        if not line.strip(" "):
            continue
        row += 1
        cells = line.split(",")
        if index >= len(cells):
            raise ValueError(f"row {row}: missing value")
        cell = cells[index].strip(" ")
        if not _INTEGER.fullmatch(cell):
            raise ValueError(f"row {row}: not a number")
        total += _to_int(cell)
    return total
