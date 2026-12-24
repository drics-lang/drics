from dataclasses import dataclass


@dataclass
class Interval:
    lo: int
    hi: int


def merge_intervals(xs: list[Interval]) -> list[Interval]:
    """Merge overlapping or touching intervals, returned sorted by lo.

    The input list and its intervals are never mutated or aliased.
    """
    merged: list[Interval] = []
    for x in sorted(xs, key=lambda i: i.lo):
        if merged and x.lo <= merged[-1].hi:
            if x.hi > merged[-1].hi:
                merged[-1].hi = x.hi
        else:
            merged.append(Interval(x.lo, x.hi))
    return merged


if __name__ == "__main__":
    assert merge_intervals([]) == []
    assert merge_intervals(
        [Interval(1, 3), Interval(2, 6), Interval(8, 10)]
    ) == [Interval(1, 6), Interval(8, 10)]
    assert merge_intervals([Interval(5, 7), Interval(1, 2)]) == [
        Interval(1, 2),
        Interval(5, 7),
    ]
    # Touching endpoints merge; merely adjacent integers do not.
    assert merge_intervals([Interval(1, 2), Interval(2, 3)]) == [Interval(1, 3)]
    assert merge_intervals([Interval(1, 2), Interval(3, 4)]) == [
        Interval(1, 2),
        Interval(3, 4),
    ]
    # Contained interval, and input left unchanged.
    data = [Interval(1, 10), Interval(2, 3), Interval(9, 12)]
    assert merge_intervals(data) == [Interval(1, 12)]
    assert data == [Interval(1, 10), Interval(2, 3), Interval(9, 12)]
    print("ok")
