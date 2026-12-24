def lcs_length(a: list[str], b: list[str]) -> int:
    """Return the length of the longest common subsequence of a and b."""
    # Keep the DP row as short as possible.
    if len(b) > len(a):
        a, b = b, a

    prev = [0] * (len(b) + 1)
    for x in a:
        curr = [0]
        for j, y in enumerate(b):
            if x == y:
                curr.append(prev[j] + 1)
            else:
                curr.append(max(prev[j + 1], curr[j]))
        prev = curr
    return prev[-1]


if __name__ == "__main__":
    assert lcs_length(["a", "b", "c", "d"], ["b", "d"]) == 2
    assert lcs_length([], ["x"]) == 0
    assert lcs_length([], []) == 0
    assert lcs_length(["x", "y", "z"], ["x", "y", "z"]) == 3
    assert lcs_length(["a", "b"], ["b", "a"]) == 1
    assert lcs_length(["a", "a", "a"], ["a", "a"]) == 2
    assert lcs_length(list("AGGTAB"), list("GXTXAYB")) == 4
    print("All tests passed.")
