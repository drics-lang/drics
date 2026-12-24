def transpose(m: list[list[int]]) -> list[list[int]]:
    """Return the transpose of matrix m (row i of result is column i of m)."""
    return [list(col) for col in zip(*m)]


if __name__ == "__main__":
    assert transpose([[1, 2, 3], [4, 5, 6]]) == [[1, 4], [2, 5], [3, 6]]
    assert transpose([]) == []
    assert transpose([[]]) == []
    assert transpose([[7]]) == [[7]]
    assert transpose([[1], [2], [3]]) == [[1, 2, 3]]
    assert transpose([[1, 2], [3, 4]]) == [[1, 3], [2, 4]]
    print("All tests passed.")
