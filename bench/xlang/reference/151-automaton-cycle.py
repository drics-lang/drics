from dataclasses import dataclass


@dataclass
class Repeat:
    start: int
    period: int


def next_row(rule: int, cells: str) -> str:
    assert 0 <= rule <= 255 and cells and all(c in "#." for c in cells)
    n = len(cells)
    out = []
    for i in range(n):
        k = 4 * (cells[i - 1] == "#") + 2 * (cells[i] == "#") + (cells[(i + 1) % n] == "#")
        out.append("#" if rule >> k & 1 else ".")
    return "".join(out)


def find_repeat(rule: int, cells: str) -> Repeat:
    assert 0 <= rule <= 255 and cells and all(c in "#." for c in cells)
    seen = {}
    g, row = 0, cells
    while row not in seen:
        seen[row] = g
        row = next_row(rule, row)
        g += 1
    return Repeat(seen[row], g - seen[row])
