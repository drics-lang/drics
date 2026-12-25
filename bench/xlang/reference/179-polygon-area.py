from dataclasses import dataclass
from enum import Enum, auto


@dataclass
class Point:
    x: int
    y: int


class Orientation(Enum):
    CLOCKWISE = auto()
    COUNTER_CLOCKWISE = auto()
    DEGENERATE = auto()


@dataclass
class PolyInfo:
    area: float
    orientation: Orientation


def polygon_info(points: list[Point]) -> PolyInfo:
    n = len(points)
    if n < 3:
        return PolyInfo(0.0, Orientation.DEGENERATE)
    s = 0
    for i in range(n):
        p, q = points[i], points[(i + 1) % n]
        s += p.x * q.y - q.x * p.y
    o = Orientation.COUNTER_CLOCKWISE if s > 0 else Orientation.CLOCKWISE if s < 0 else Orientation.DEGENERATE
    return PolyInfo(abs(s) / 2, o)
