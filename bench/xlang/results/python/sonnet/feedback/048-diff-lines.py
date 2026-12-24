def diff(a: list[str], b: list[str]) -> list[str]:
    """Return an edit script turning a into b, keeping an LCS of the two."""
    n, m = len(a), len(b)
    # table[i][j] is the LCS length of a[i:] and b[j:].
    table = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        row, below = table[i], table[i + 1]
        for j in range(m - 1, -1, -1):
            if a[i] == b[j]:
                row[j] = below[j + 1] + 1
            else:
                row[j] = max(below[j], row[j + 1])

    result = []
    i = j = 0
    while i < n and j < m:
        if a[i] == b[j]:
            result.append("  " + a[i])
            i += 1
            j += 1
        elif table[i + 1][j] >= table[i][j + 1]:
            result.append("- " + a[i])
            i += 1
        else:
            result.append("+ " + b[j])
            j += 1
    result.extend("- " + line for line in a[i:])
    result.extend("+ " + line for line in b[j:])
    return result
