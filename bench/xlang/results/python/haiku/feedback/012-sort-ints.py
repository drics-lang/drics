def _merge(left: list[int], right: list[int]) -> list[int]:
    merged: list[int] = []
    i = 0
    j = 0
    while i < len(left) and j < len(right):
        if left[i] <= right[j]:
            merged.append(left[i])
            i += 1
        else:
            merged.append(right[j])
            j += 1
    merged.extend(left[i:])
    merged.extend(right[j:])
    return merged


def _merge_sort(items: list[int]) -> list[int]:
    n = len(items)
    if n <= 1:
        return list(items)
    mid = n // 2
    left = _merge_sort(items[:mid])
    right = _merge_sort(items[mid:])
    return _merge(left, right)


def sort_ints(xs: list[int]) -> list[int]:
    return _merge_sort(list(xs))


if __name__ == "__main__":
    assert sort_ints([3, 1, 2]) == [1, 2, 3]
    assert sort_ints([]) == []
    assert sort_ints([5, -1, 5, 0]) == [-1, 0, 5, 5]
    assert sort_ints([1]) == [1]
    assert sort_ints([2, 2, 2]) == [2, 2, 2]
    assert sort_ints([-3, -10, 7, 0, 7]) == [-10, -3, 0, 7, 7]
    data = [4, 2, 9]
    result = sort_ints(data)
    assert data == [4, 2, 9]
    assert result is not data
