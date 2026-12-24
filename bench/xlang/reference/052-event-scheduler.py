import heapq
from dataclasses import dataclass
from typing import Callable


@dataclass
class Event:
    time: int
    name: str


def simulate(start: list[Event], handler: Callable[[Event], list[Event]], limit: int) -> list[str]:
    assert limit > 0
    heap, seq = [], 0
    for e in start:
        heapq.heappush(heap, (e.time, seq, e)); seq += 1
    log, taken = [], 0
    while heap:
        if taken == limit:
            raise ValueError(f"stopped after {limit} events")
        _, _, e = heapq.heappop(heap)
        taken += 1
        log.append(f"{e.time} {e.name}")
        for f in handler(e):
            if f.time < e.time:
                raise ValueError(f"{e.name} at {e.time} schedules {f.name} at {f.time} in the past")
            heapq.heappush(heap, (f.time, seq, f)); seq += 1
    return log
