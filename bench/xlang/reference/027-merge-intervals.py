from dataclasses import dataclass


@dataclass
class Interval:
    lo: int
    hi: int


def merge_intervals(xs: list[Interval]) -> list[Interval]:
    out = []
    for iv in sorted(xs, key=lambda i: i.lo):
        if out and iv.lo <= out[-1].hi:
            out[-1] = Interval(out[-1].lo, max(out[-1].hi, iv.hi))
        else:
            out.append(Interval(iv.lo, iv.hi))
    return out
