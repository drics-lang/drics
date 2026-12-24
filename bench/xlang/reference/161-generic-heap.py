from typing import Callable, TypeVar

T = TypeVar("T")


def _push(h: list, x, before: Callable) -> None:
    h.append(x)
    i = len(h) - 1
    while i > 0:
        p = (i - 1) // 2
        if before(h[i], h[p]):
            h[i], h[p] = h[p], h[i]
            i = p
        else:
            break


def _pop(h: list, before: Callable):
    top = h[0]
    last = h.pop()
    if h:
        h[0] = last
        i, n = 0, len(h)
        while True:
            l, r, b = 2 * i + 1, 2 * i + 2, i
            if l < n and before(h[l], h[b]):
                b = l
            if r < n and before(h[r], h[b]):
                b = r
            if b == i:
                break
            h[i], h[b] = h[b], h[i]
            i = b
    return top


def _medians(xs: list[T]) -> list[T]:
    lo, hi = [], []  # lo: max-heap of the lower half, hi: min-heap of the upper half
    gt = lambda a, b: a > b
    lt = lambda a, b: a < b
    out = []
    for x in xs:
        if not lo or x <= lo[0]:
            _push(lo, x, gt)
        else:
            _push(hi, x, lt)
        if len(lo) > len(hi) + 1:
            _push(hi, _pop(lo, gt), lt)
        elif len(hi) > len(lo):
            _push(lo, _pop(hi, lt), gt)
        out.append(lo[0])
    return out


def running_medians_int(xs: list[int]) -> list[int]:
    return _medians(xs)


def running_medians_str(xs: list[str]) -> list[str]:
    return _medians(xs)
