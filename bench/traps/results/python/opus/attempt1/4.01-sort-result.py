def median_low(xs: list[int]) -> int | None:
    """Return the lower median of xs, or None if xs is empty."""
    if not xs:
        return None
    ordered = sorted(xs)
    return ordered[(len(ordered) - 1) // 2]


def reverse_alpha(words: list[str]) -> list[str]:
    """Return the distinct words in descending plain string order."""
    return sorted(set(words), reverse=True)


if __name__ == "__main__":
    xs = [3, 1, 2]
    assert median_low(xs) == 2
    assert xs == [3, 1, 2]
    assert median_low([]) is None
    assert median_low([4, 1, 3, 2]) == 2
    assert median_low([7]) == 7

    ws = ["pear", "apple", "fig"]
    assert reverse_alpha(ws) == ["pear", "fig", "apple"]
    assert ws == ["pear", "apple", "fig"]
    assert reverse_alpha(["a", "B", "a", "b"]) == ["b", "a", "B"]
    assert reverse_alpha([]) == []
    print("ok")
