def lcs_length(a: list[str], b: list[str]) -> int:
    """Return the length of the longest common subsequence of a and b."""
    n, m = len(a), len(b)
    if n == 0 or m == 0:
        return 0
    # Keep only one row of the DP table at a time, indexed over b.
    prev = [0] * (m + 1)
    for i in range(1, n + 1):
        curr = [0] * (m + 1)
        ai = a[i - 1]
        for j in range(1, m + 1):
            if ai == b[j - 1]:
                curr[j] = prev[j - 1] + 1
            else:
                curr[j] = curr[j - 1] if curr[j - 1] > prev[j] else prev[j]
        prev = curr
    return prev[m]


if __name__ == "__main__":
    assert lcs_length(['a', 'b', 'c', 'd'], ['b', 'd']) == 2
    assert lcs_length([], ['x']) == 0
    assert lcs_length(['x', 'y', 'z'], ['x', 'y', 'z']) == 3
    assert lcs_length(['x', 'y', 'z'], ['z', 'y', 'x']) == 1
    assert lcs_length(['a'], []) == 0
    assert lcs_length(['a', 'a', 'a'], ['a', 'a']) == 2
    print("all tests passed")
