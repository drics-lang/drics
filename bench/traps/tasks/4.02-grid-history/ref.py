from dataclasses import dataclass


@dataclass
class Move:
    row: int
    col: int
    delta: int


def history(grid: list[list[int]], moves: list[Move]) -> list[list[list[int]]]:
    g = [row[:] for row in grid]
    out = []
    for k, m in enumerate(moves, 1):
        if not (0 <= m.row < len(g)) or not (0 <= m.col < len(g[m.row])):
            raise ValueError(f"move {k} out of bounds")
        g[m.row][m.col] += m.delta
        out.append([row[:] for row in g])
    return out
