from dataclasses import dataclass


@dataclass
class Move:
    row: int
    col: int
    delta: int


def _snapshot(grid: list[list[int]]) -> list[list[int]]:
    return [list(row) for row in grid]


def history(grid: list[list[int]], moves: list[Move]) -> list[list[list[int]]]:
    current = _snapshot(grid)
    result: list[list[list[int]]] = []
    for k, move in enumerate(moves, start=1):
        r, c = move.row, move.col
        if not (0 <= r < len(current) and 0 <= c < len(current[r])):
            raise ValueError(f"move {k} out of bounds")
        current[r][c] += move.delta
        result.append(_snapshot(current))
    return result


if __name__ == "__main__":
    def raises(fn, msg):
        try:
            fn()
        except ValueError as e:
            return str(e) == msg
        return False

    g = [[0, 0], [0, 0]]
    assert history(g, [Move(0, 1, 5), Move(1, 0, 2)]) == [
        [[0, 5], [0, 0]],
        [[0, 5], [2, 0]],
    ]
    assert g == [[0, 0], [0, 0]]

    g = [[1]]
    assert raises(lambda: history(g, [Move(0, 0, 1), Move(0, 1, 1)]), "move 2 out of bounds")

    g = [[1, 2]]
    assert history(g, []) == []

    g = [[1, 2], [3]]
    assert history(g, [Move(1, 0, 4)]) == [[[1, 2], [7]]]
    assert raises(lambda: history(g, [Move(1, 1, 1)]), "move 1 out of bounds")
    assert raises(lambda: history(g, [Move(-1, 0, 1)]), "move 1 out of bounds")

    print("all tests passed")
