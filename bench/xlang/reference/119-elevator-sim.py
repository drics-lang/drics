from dataclasses import dataclass


@dataclass
class Call:
    at: int
    floor: int


@dataclass
class Stop:
    tick: int
    floor: int


def elevator_stops(start: int, calls: list[Call]) -> list[Stop]:
    by_tick: dict[int, list[int]] = {}
    for c in calls:
        by_tick.setdefault(c.at, []).append(c.floor)
    last = max(by_tick) if by_tick else -1
    pending: set[int] = set()
    floor, direction = start, 0
    stops = []
    t = 0
    while t <= last or pending:
        pending.update(by_tick.get(t, []))
        if floor in pending:
            pending.discard(floor)
            stops.append(Stop(t, floor))
        elif not pending:
            direction = 0
        else:
            above = [f for f in pending if f > floor]
            below = [f for f in pending if f < floor]
            if not ((direction == 1 and above) or (direction == -1 and below)):
                if not below:
                    direction = 1
                elif not above:
                    direction = -1
                else:
                    direction = 1 if min(above) - floor <= floor - max(below) else -1
            floor += direction
        t += 1
    return stops
