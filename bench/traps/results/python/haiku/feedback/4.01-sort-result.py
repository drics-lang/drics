def median_low(xs: list[int]) -> int | None:
    if not xs:
        return None
    ordered = sorted(xs)
    return ordered[(len(ordered) - 1) // 2]


def reverse_alpha(words: list[str]) -> list[str]:
    return sorted(set(words), reverse=True)


if __name__ == "__main__":
    xs = [3, 1, 2]
    assert median_low(xs) == 2
    assert xs == [3, 1, 2]

    assert median_low([]) is None
    assert median_low([4, 1, 3, 2]) == 2
    assert median_low([5]) == 5
    assert median_low([7, 7, 1]) == 7

    ws = ["pear", "apple", "fig"]
    assert reverse_alpha(ws) == ["pear", "fig", "apple"]
    assert ws == ["pear", "apple", "fig"]

    assert reverse_alpha(["b", "a", "b", "B"]) == ["b", "a", "B"]
    assert reverse_alpha([]) == []

    print("all tests passed")
