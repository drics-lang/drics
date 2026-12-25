from dataclasses import dataclass


@dataclass
class PopResult:
    top: int
    rest: list[int]


def is_min_heap(xs: list[int]) -> bool:
    return all(xs[(i - 1) // 2] <= xs[i] for i in range(1, len(xs)))


def heap_push(heap: list[int], x: int) -> list[int]:
    assert is_min_heap(heap)
    h = list(heap)
    h.append(x)
    i = len(h) - 1
    while i > 0 and h[(i - 1) // 2] > h[i]:
        p = (i - 1) // 2
        h[p], h[i] = h[i], h[p]
        i = p
    assert is_min_heap(h)
    return h


def heap_pop(heap: list[int]) -> PopResult:
    assert len(heap) >= 1 and is_min_heap(heap)
    h = list(heap)
    top = h[0]
    last = h.pop()
    if h:
        h[0] = last
        i = 0
        while True:
            c = 2 * i + 1
            if c >= len(h):
                break
            if c + 1 < len(h) and h[c + 1] < h[c]:
                c += 1
            if h[c] < h[i]:
                h[c], h[i] = h[i], h[c]
                i = c
            else:
                break
    assert is_min_heap(h)
    return PopResult(top, h)


def _is_int(s):
    t = s[1:] if s.startswith("-") else s
    return 1 <= len(t) <= 12 and all("0" <= c <= "9" for c in t)


def run_heap(ops: list[str]) -> list[int]:
    h = []
    out = []
    for i, op in enumerate(ops):
        if op == "pop":
            if not h:
                raise ValueError(f"pop from empty heap at {i}")
            r = heap_pop(h)
            out.append(r.top)
            h = r.rest
        elif op.startswith("push ") and _is_int(op[5:]):
            h = heap_push(h, int(op[5:]))
        else:
            raise ValueError(f"bad op at {i}")
    return out
