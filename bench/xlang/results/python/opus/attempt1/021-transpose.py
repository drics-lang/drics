def transpose(m: list[list[int]]) -> list[list[int]]:
    """Return the transpose of m; an empty list if m or its rows are empty."""
    return [list(column) for column in zip(*m)]


if __name__ == "__main__":
    assert transpose([[1, 2, 3], [4, 5, 6]]) == [[1, 4], [2, 5], [3, 6]]
    assert transpose([]) == []
    assert transpose([[]]) == []
    assert transpose([[], []]) == []
    assert transpose([[7]]) == [[7]]
    assert transpose([[1, 2, 3]]) == [[1], [2], [3]]
    assert transpose([[1], [2], [3]]) == [[1, 2, 3]]
