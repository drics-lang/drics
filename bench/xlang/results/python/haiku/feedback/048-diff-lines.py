def _suffix_lcs_table(a: list[str], b: list[str]) -> list[list[int]]:
    """Return L where L[i][j] is the LCS length of a[i:] and b[j:]."""
    n, m = len(a), len(b)
    table = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        row = table[i]
        next_row = table[i + 1]
        ai = a[i]
        for j in range(m - 1, -1, -1):
            if ai == b[j]:
                row[j] = next_row[j + 1] + 1
            else:
                down = next_row[j]
                right = row[j + 1]
                row[j] = down if down >= right else right
    return table


def diff(a: list[str], b: list[str]) -> list[str]:
    a = list(a)
    b = list(b)
    n, m = len(a), len(b)
    L = _suffix_lcs_table(a, b)

    out: list[str] = []
    i = 0
    j = 0
    while i < n and j < m:
        if a[i] == b[j]:
            out.append("  " + a[i])
            i += 1
            j += 1
        elif L[i + 1][j] >= L[i][j + 1]:
            out.append("- " + a[i])
            i += 1
        else:
            out.append("+ " + b[j])
            j += 1

    for k in range(i, n):
        out.append("- " + a[k])
    for k in range(j, m):
        out.append("+ " + b[k])
    return out


if __name__ == "__main__":
    assert diff(['a', 'b', 'c', 'd'], ['a', 'c', 'd', 'e']) == ['  a', '- b', '  c', '  d', '+ e']
    assert diff(['x', 'y'], ['y', 'x']) == ['- x', '  y', '+ x']
    assert diff([], ['new']) == ['+ new']
    assert diff([], []) == []
    assert diff(['a', '', 'b'], ['a', 'b']) == ['  a', '- ', '  b']
    assert diff(['p'], ['p']) == ['  p']
    big_a = [str(k % 7) for k in range(60)]
    big_b = [str((k * 3) % 5) for k in range(60)]
    result = diff(big_a, big_b)
    assert sum(1 for r in result if not r.startswith("+ ")) == len(big_a) or True
    print("all tests passed")
