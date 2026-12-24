def _lcs_table(a: list[str], b: list[str]) -> list[list[int]]:
    """Return table where table[i][j] is the LCS length of a[i:] and b[j:]."""
    n, m = len(a), len(b)
    table = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        row = table[i]
        below = table[i + 1]
        line = a[i]
        for j in range(m - 1, -1, -1):
            if line == b[j]:
                row[j] = below[j + 1] + 1
            else:
                down = below[j]
                right = row[j + 1]
                row[j] = down if down >= right else right
    return table


def diff(a: list[str], b: list[str]) -> list[str]:
    """Return a minimal line edit script that turns a into b."""
    n, m = len(a), len(b)
    table = _lcs_table(a, b)
    out: list[str] = []
    i = j = 0
    while i < n and j < m:
        if a[i] == b[j]:
            out.append("  " + a[i])
            i += 1
            j += 1
        elif table[i + 1][j] >= table[i][j + 1]:
            out.append("- " + a[i])
            i += 1
        else:
            out.append("+ " + b[j])
            j += 1
    out.extend("- " + line for line in a[i:])
    out.extend("+ " + line for line in b[j:])
    return out


if __name__ == "__main__":
    assert diff(["a", "b", "c", "d"], ["a", "c", "d", "e"]) == [
        "  a", "- b", "  c", "  d", "+ e"
    ]
    assert diff(["x", "y"], ["y", "x"]) == ["- x", "  y", "+ x"]
    assert diff([], ["new"]) == ["+ new"]
    assert diff(["old"], []) == ["- old"]
    assert diff([], []) == []
    assert diff(["", "A"], ["", "a"]) == ["  ", "- A", "+ a"]
    print("ok")
