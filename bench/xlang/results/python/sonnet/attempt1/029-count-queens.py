def count_queens(n: int) -> int:
    """Return the number of solutions to the n-queens problem for 0 <= n <= 8."""
    assert 0 <= n <= 8

    def place(row: int, cols: int, diag: int, anti: int) -> int:
        if row == n:
            return 1
        total = 0
        for col in range(n):
            c = 1 << col
            d = 1 << (row + col)
            a = 1 << (row - col + n - 1)
            if not (cols & c or diag & d or anti & a):
                total += place(row + 1, cols | c, diag | d, anti | a)
        return total

    return place(0, 0, 0, 0)


if __name__ == "__main__":
    expected = [1, 1, 0, 0, 2, 10, 4, 40, 92]
    for size, value in enumerate(expected):
        assert count_queens(size) == value
