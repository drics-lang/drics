def pascal_row(n: int) -> list[int]:
    assert 0 <= n <= 56
    row = [1]
    for k in range(n):
        row.append(row[-1] * (n - k) // (k + 1))
    assert len(row) == n + 1 and row[0] == 1 and row[-1] == 1
    return row
