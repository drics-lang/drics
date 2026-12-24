from __future__ import annotations

from dataclasses import dataclass


@dataclass
class Interval:
    lo: int
    hi: int


def merge_intervals(xs: list[Interval]) -> list[Interval]:
    result: list[Interval] = []
    for iv in sorted(xs, key=lambda i: (i.lo, i.hi)):
        if result and iv.lo <= result[-1].hi:
            if iv.hi > result[-1].hi:
                result[-1].hi = iv.hi
        else:
            result.append(Interval(lo=iv.lo, hi=iv.hi))
    return result


if __name__ == "__main__":
    assert merge_intervals([]) == []
    assert merge_intervals([Interval(lo=1, hi=3), Interval(lo=2, hi=6), Interval(lo=8, hi=10)]) == [
        Interval(lo=1, hi=6),
        Interval(lo=8, hi=10),
    ]
    assert merge_intervals([Interval(lo=5, hi=7), Interval(lo=1, hi=2)]) == [
        Interval(lo=1, hi=2),
        Interval(lo=5, hi=7),
    ]
    assert merge_intervals([Interval(lo=1, hi=4), Interval(lo=4, hi=5)]) == [Interval(lo=1, hi=5)]
    assert merge_intervals([Interval(lo=1, hi=10), Interval(lo=2, hi=3)]) == [Interval(lo=1, hi=10)]
    assert merge_intervals([Interval(lo=3, hi=3)]) == [Interval(lo=3, hi=3)]
    print("all tests passed")
