from dataclasses import dataclass


@dataclass
class Interval:
    lo: int
    hi: int


def merge_intervals(xs: list[Interval]) -> list[Interval]:
    merged: list[Interval] = []
    for cur in sorted(xs, key=lambda i: i.lo):
        if merged and cur.lo <= merged[-1].hi:
            merged[-1].hi = max(merged[-1].hi, cur.hi)
        else:
            merged.append(Interval(cur.lo, cur.hi))
    return merged
