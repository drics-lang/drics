def count_of(items: list[str], target: str) -> int:
    """Return the number of items exactly equal to target (case-sensitive)."""
    count = 0
    for item in items:
        if item == target:
            count += 1
    return count


if __name__ == "__main__":
    assert count_of(['a', 'b', 'a'], 'a') == 2
    assert count_of([], 'a') == 0
    assert count_of(['A', 'a'], 'a') == 1
    assert count_of(['a', 'a', 'a'], 'a') == 3
    assert count_of(['ab', 'a', ''], '') == 1
    assert count_of([''], '') == 1
    assert count_of(['b'], 'a') == 0
    print("All tests passed.")
