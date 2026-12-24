def count_queens(n: int) -> int:
    assert 0 <= n and n <= 8

    full = (1 << n) - 1

    def _solve(cols: int, left: int, right: int) -> int:
        # cols: occupied columns; left/right: attacked diagonals shifted to the current row
        if cols == full:
            return 1
        total = 0
        avail = full & ~(cols | left | right)
        while avail:
            bit = avail & -avail
            avail ^= bit
            total += _solve(
                cols | bit,
                ((left | bit) << 1) & full,
                (right | bit) >> 1,
            )
        return total

    return _solve(0, 0, 0)


if __name__ == "__main__":
    assert count_queens(0) == 1
    assert count_queens(1) == 1
    assert count_queens(2) == 0
    assert count_queens(3) == 0
    assert count_queens(4) == 2
    assert count_queens(5) == 10
    assert count_queens(6) == 4
    assert count_queens(7) == 40
    assert count_queens(8) == 92
    print("all tests passed")
