from dataclasses import dataclass


@dataclass
class Move:
    row: int
    col: int
    delta: int


def history(grid: list[list[int]], moves: list[Move]) -> list[list[list[int]]]:
    current = [list(row) for row in grid]
    snapshots: list[list[list[int]]] = []
    for k, move in enumerate(moves, start=1):
        # Explicit lower bounds: negative indices must not wrap around.
        if not (
            0 <= move.row < len(current)
            and 0 <= move.col < len(current[move.row])
        ):
            raise ValueError(f"move {k} out of bounds")
        current[move.row][move.col] += move.delta
        # Copy every row so snapshots share no lists with each other.
        snapshots.append([list(row) for row in current])
    return snapshots


if __name__ == "__main__":
    def raises(fn, message):
        try:
            fn()
        except ValueError as e:
            return str(e) == message
        return False

    g = [[0, 0], [0, 0]]
    assert history(g, [Move(0, 1, 5), Move(1, 0, 2)]) == [
        [[0, 5], [0, 0]],
        [[0, 5], [2, 0]],
    ]
    assert g == [[0, 0], [0, 0]]

    g = [[1]]
    assert raises(
        lambda: history(g, [Move(0, 0, 1), Move(0, 1, 1)]),
        "move 2 out of bounds",
    )
    assert g == [[1]]

    assert history([[1, 2]], []) == []
    assert raises(lambda: history([[1]], [Move(-1, 0, 1)]), "move 1 out of bounds")
    assert raises(lambda: history([[1]], [Move(0, -1, 1)]), "move 1 out of bounds")
    assert raises(lambda: history([], [Move(0, 0, 1)]), "move 1 out of bounds")
    assert history([[], [1, 2]], [Move(1, 1, 3)]) == [[[], [1, 5]]]

    snaps = history([[0], [0]], [Move(0, 0, 1), Move(0, 0, 1)])
    snaps[0][1][0] = 99
    assert snaps[1] == [[2], [0]]
    print("ok")
