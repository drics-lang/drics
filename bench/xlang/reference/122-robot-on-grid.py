from dataclasses import dataclass
from enum import Enum, auto


@dataclass
class Pos:
    x: int
    y: int


class Heading(Enum):
    NORTH = auto()
    EAST = auto()
    SOUTH = auto()
    WEST = auto()


@dataclass
class RobotEnd:
    x: int
    y: int
    heading: Heading
    blocked: int


ORDER = [Heading.NORTH, Heading.EAST, Heading.SOUTH, Heading.WEST]
STEP = {Heading.NORTH: (0, 1), Heading.EAST: (1, 0), Heading.SOUTH: (0, -1), Heading.WEST: (-1, 0)}


def run_robot(width: int, height: int, obstacles: list[Pos], commands: str) -> RobotEnd:
    for i, c in enumerate(commands):
        if c not in "LRFB":
            raise ValueError(f"bad command {c} at {i}")
    blocked_cells = {(p.x, p.y) for p in obstacles}
    x, y, h, blocked = 0, 0, 0, 0
    for c in commands:
        if c == "L":
            h = (h + 3) % 4
        elif c == "R":
            h = (h + 1) % 4
        else:
            dx, dy = STEP[ORDER[h]]
            if c == "B":
                dx, dy = -dx, -dy
            nx, ny = x + dx, y + dy
            if 0 <= nx < width and 0 <= ny < height and (nx, ny) not in blocked_cells:
                x, y = nx, ny
            else:
                blocked += 1
    return RobotEnd(x, y, ORDER[h], blocked)
