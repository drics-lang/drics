from dataclasses import dataclass


@dataclass
class Move:
    row: int
    col: int
    delta: int


def history(grid: list[list[int]], moves: list[Move]) -> list[list[list[int]]]:
    current = [list(row) for row in grid]
    snapshots = []
    for number, move in enumerate(moves, start=1):
        # Negative indices would silently wrap around in Python, so reject them.
        if not (0 <= move.row < len(current) and 0 <= move.col < len(current[move.row])):
            raise ValueError(f"move {number} out of bounds")
        current[move.row][move.col] += move.delta
        snapshots.append([list(row) for row in current])
    return snapshots
