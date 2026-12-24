from collections import deque
from dataclasses import dataclass


@dataclass
class Car:
    at: int
    lane: str


_NAMES = ["NS green", "NS yellow", "EW green", "EW yellow"]


def _run(green_ns, green_ew, yellow, cars, ticks):
    assert green_ns >= 1 and green_ew >= 1 and yellow >= 1 and ticks >= 0
    for car in cars:
        assert car.at >= 0 and car.lane in ("N", "S", "E", "W")
    length = [green_ns, yellow, green_ew, yellow]
    arrivals = {}
    for i, car in enumerate(cars):
        arrivals.setdefault(car.at, []).append(i)
    q = {k: deque() for k in "NSEW"}
    left = [-1] * len(cars)
    log = []
    phase, remaining = 0, green_ns
    for t in range(ticks):
        for i in arrivals.get(t, []):
            q[cars[i].lane].append(i)
        log.append(_NAMES[phase])
        if phase in (0, 2):
            road, other = ("NS", "EW") if phase == 0 else ("EW", "NS")
            for lane in road:
                if q[lane]:
                    left[q[lane].popleft()] = t
        remaining -= 1
        change = remaining == 0
        if phase in (0, 2) and not change:
            road, other = ("NS", "EW") if phase == 0 else ("EW", "NS")
            if not q[road[0]] and not q[road[1]] and (q[other[0]] or q[other[1]]):
                change = True
        if change:
            phase = (phase + 1) % 4
            remaining = length[phase]
    return left, log


def traffic(green_ns: int, green_ew: int, yellow: int, cars: list[Car], ticks: int) -> list[int]:
    return _run(green_ns, green_ew, yellow, cars, ticks)[0]


def light_log(green_ns: int, green_ew: int, yellow: int, cars: list[Car], ticks: int) -> list[str]:
    return _run(green_ns, green_ew, yellow, cars, ticks)[1]
