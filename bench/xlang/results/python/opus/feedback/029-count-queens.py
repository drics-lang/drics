def _count_from(full: int, cols: int, left: int, right: int) -> int:
    """Count completions given bitmasks of attacked columns in the current row.

    full:  mask with one bit set per column of the board
    cols:  columns already occupied
    left:  columns attacked along diagonals moving towards higher bits
    right: columns attacked along diagonals moving towards lower bits
    """
    if cols == full:
        return 1
    total = 0
    free = full & ~(cols | left | right)
    while free:
        bit = free & -free
        free ^= bit
        total += _count_from(
            full,
            cols | bit,
            ((left | bit) << 1) & full,
            (right | bit) >> 1,
        )
    return total


def count_queens(n: int) -> int:
    """Return the number of ways to place n non-attacking queens on an n x n board."""
    assert 0 <= n and n <= 8
    return _count_from((1 << n) - 1, 0, 0, 0)


if __name__ == "__main__":
    expected = [1, 1, 0, 0, 2, 10, 4, 40, 92]
    for size, want in enumerate(expected):
        got = count_queens(size)
        assert got == want, (size, got, want)
    for bad in (-1, 9):
        try:
            count_queens(bad)
        except AssertionError:
            pass
        else:
            raise SystemExit(f"precondition not enforced for n={bad}")
    print("all tests passed")
