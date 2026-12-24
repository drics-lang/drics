def sort_ints(xs: list[int]) -> list[int]:
    """Return a new list with the integers of xs in ascending order (merge sort)."""
    result = list(xs)
    n = len(result)
    width = 1
    while width < n:
        merged = []
        for start in range(0, n, 2 * width):
            mid = min(start + width, n)
            end = min(start + 2 * width, n)
            i, j = start, mid
            while i < mid and j < end:
                if result[j] < result[i]:
                    merged.append(result[j])
                    j += 1
                else:
                    merged.append(result[i])
                    i += 1
            merged.extend(result[i:mid])
            merged.extend(result[j:end])
        result = merged
        width *= 2
    return result


if __name__ == "__main__":
    assert sort_ints([3, 1, 2]) == [1, 2, 3]
    assert sort_ints([]) == []
    assert sort_ints([5, -1, 5, 0]) == [-1, 0, 5, 5]
