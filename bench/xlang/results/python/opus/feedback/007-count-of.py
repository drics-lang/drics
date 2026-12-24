def count_of(items: list[str], target: str) -> int:
    """Return how many items are exactly equal to target (case-sensitive)."""
    return sum(1 for item in items if item == target)


if __name__ == "__main__":
    assert count_of(['a', 'b', 'a'], 'a') == 2
    assert count_of([], 'a') == 0
    assert count_of(['A', 'a'], 'a') == 1
    assert count_of(['', 'a', ''], '') == 2
    assert count_of(['aa', 'a '], 'a') == 0
