def merge_sorted(a: list[int], b: list[int]) -> list[int]:
    """Merge two ascending lists into one new ascending list in O(len(a) + len(b))."""
    result: list[int] = []
    i = j = 0
    len_a, len_b = len(a), len(b)

    while i < len_a and j < len_b:
        if a[i] <= b[j]:
            result.append(a[i])
            i += 1
        else:
            result.append(b[j])
            j += 1

    # At most one of these still has elements left.
    result.extend(a[i:])
    result.extend(b[j:])
    return result


if __name__ == "__main__":
    assert merge_sorted([1, 4, 9], [2, 3, 10]) == [1, 2, 3, 4, 9, 10]
    assert merge_sorted([], []) == []
    assert merge_sorted([1, 1], [1]) == [1, 1, 1]
    assert merge_sorted([], [1, 2]) == [1, 2]
    assert merge_sorted([1, 2], []) == [1, 2]
    assert merge_sorted([-3, 0], [-5, -3, 7]) == [-5, -3, -3, 0, 7]
    x, y = [1, 3], [2]
    merged = merge_sorted(x, y)
    assert merged == [1, 2, 3] and x == [1, 3] and y == [2]
    print("All tests passed")
