import re

_INTEGER = re.compile(r"[+-]?[0-9]+")
_CHUNK = 4000  # stay below Python's int/str conversion digit limit


def _parse_int(text: str) -> int:
    """Convert an already validated integer string of any length."""
    digits = text.lstrip("+-")
    value = 0
    for start in range(0, len(digits), _CHUNK):
        part = digits[start:start + _CHUNK]
        value = value * 10 ** len(part) + int(part)
    return -value if text.startswith("-") else value


def column_total(csv: str, column: str) -> int:
    if not csv.strip():
        raise ValueError("empty input")

    lines = csv.split("\n")
    names = [name.strip() for name in lines[0].split(",")]
    if column not in names:
        raise ValueError("no column " + column)
    index = names.index(column)

    total = 0
    row = 0
    for line in lines[1:]:
        if not line.strip():
            continue
        row += 1
        cells = line.split(",")
        if index >= len(cells):
            raise ValueError(f"row {row}: missing value")
        cell = cells[index].strip()
        if not _INTEGER.fullmatch(cell):
            raise ValueError(f"row {row}: not a number")
        total += _parse_int(cell)
    return total


if __name__ == "__main__":
    def _error(csv, column):
        try:
            column_total(csv, column)
        except ValueError as exc:
            return str(exc)
        return None

    assert column_total("name,qty\napple,3\npear,4", "qty") == 7
    assert column_total("name,qty\n", "qty") == 0
    assert column_total("name, qty\napple, 3\n\npear ,  10 \n", "qty") == 13
    assert column_total("q\n-5\n+2", "q") == -3
    assert _error("", "q") == "empty input"
    assert _error("   ", "q") == "empty input"
    assert _error("a,b\n1,2", "c") == "no column c"
    assert _error("a,b\n1,2\n\n3", "b") == "row 2: missing value"
    assert _error("a,b\n1,x", "b") == "row 1: not a number"
    assert _error("a,b\n1,", "b") == "row 1: not a number"
    print("ok")
