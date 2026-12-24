from bisect import bisect_left, bisect_right


def count_in_range(xs: list[int], lo: int, hi: int) -> int:
    if lo > hi:
        return 0
    return bisect_right(xs, hi) - bisect_left(xs, lo)
