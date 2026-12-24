def merge_sorted(a: list[int], b: list[int]) -> list[int]:
    result = []
    i, j = 0, 0
    len_a, len_b = len(a), len(b)
    while i < len_a and j < len_b:
        if a[i] <= b[j]:
            result.append(a[i])
            i += 1
        else:
            result.append(b[j])
            j += 1
    if i < len_a:
        result.extend(a[i:])
    if j < len_b:
        result.extend(b[j:])
    return result


if __name__ == "__main__":
    assert merge_sorted([1, 4, 9], [2, 3, 10]) == [1, 2, 3, 4, 9, 10]
    assert merge_sorted([], []) == []
    assert merge_sorted([1, 1], [1]) == [1, 1, 1]
    assert merge_sorted([], [1, 2]) == [1, 2]
    assert merge_sorted([5], []) == [5]
    assert merge_sorted([-3, 0, 0], [-3, 2]) == [-3, -3, 0, 0, 2]
    print("all tests passed")
