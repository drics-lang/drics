import heapq


def _check(xs, name):
    for i in range(1, len(xs)):
        if xs[i] <= xs[i - 1]:
            raise ValueError(f"{name} is not sorted at {i}")


OPS = ("union", "intersection", "difference", "symmetric")


def _op(a, b, op):
    if op not in OPS:
        raise ValueError(f"unknown op {op}")
    _check(a, "a")
    _check(b, "b")
    sa, sb = set(a), set(b)
    r = {"union": sa | sb, "intersection": sa & sb, "difference": sa - sb, "symmetric": sa ^ sb}[op]
    return sorted(r)


def set_op_int(a: list[int], b: list[int], op: str) -> list[int]:
    return _op(a, b, op)


def set_op_str(a: list[str], b: list[str], op: str) -> list[str]:
    return _op(a, b, op)


def union_all_int(lists: list[list[int]]) -> list[int]:
    for k, xs in enumerate(lists):
        _check(xs, f"list {k}")
    out = []
    for x in heapq.merge(*lists):
        if not out or out[-1] != x:
            out.append(x)
    return out
