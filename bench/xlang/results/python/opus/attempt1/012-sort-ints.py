def sort_ints(xs: list[int]) -> list[int]:
    """Return a new list with the numbers of xs in ascending order.

    Uses an iterative bottom-up merge sort: O(n log n) time in the worst
    case, no recursion, and the input list is left unmodified.
    """
    src = list(xs)
    n = len(src)
    width = 1
    while width < n:
        dst = []
        for lo in range(0, n, 2 * width):
            mid = min(lo + width, n)
            hi = min(lo + 2 * width, n)
            _merge_into(dst, src, lo, mid, hi)
        src = dst
        width *= 2
    return src


def _merge_into(dst: list[int], src: list[int], lo: int, mid: int, hi: int) -> None:
    """Append the merge of sorted runs src[lo:mid] and src[mid:hi] to dst."""
    i, j = lo, mid
    while i < mid and j < hi:
        if src[j] < src[i]:
            dst.append(src[j])
            j += 1
        else:
            dst.append(src[i])
            i += 1
    dst.extend(src[i:mid])
    dst.extend(src[j:hi])


if __name__ == "__main__":
    assert sort_ints([3, 1, 2]) == [1, 2, 3]
    assert sort_ints([]) == []
    assert sort_ints([5, -1, 5, 0]) == [-1, 0, 5, 5]
    assert sort_ints([7]) == [7]
    assert sort_ints([2, 2, 2]) == [2, 2, 2]
    assert sort_ints(list(range(1000, -1, -1))) == list(range(1001))
    assert sort_ints([10**30, -(10**30), 0]) == [-(10**30), 0, 10**30]

    original = [3, 2, 1]
    result = sort_ints(original)
    assert original == [3, 2, 1]
    assert result is not original

    single = [1]
    assert sort_ints(single) is not single

    print("All tests passed.")
