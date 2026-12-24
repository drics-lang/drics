from dataclasses import dataclass


@dataclass
class Square:
    side: int


@dataclass
class Rect:
    width: int
    height: int


@dataclass
class Tri:
    base: int
    height: int


Shape = Square | Rect | Tri


def _area(s: Shape) -> int:
    if isinstance(s, Square):
        return s.side * s.side
    if isinstance(s, Rect):
        return s.width * s.height
    return s.base * s.height // 2


def largest_index(shapes: list[Shape]) -> int | None:
    best = None
    for i, s in enumerate(shapes):
        if best is None or _area(s) > _area(shapes[best]):
            best = i
    return best
