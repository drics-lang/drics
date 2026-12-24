import heapq
from dataclasses import dataclass
from typing import Callable


@dataclass
class Event:
    time: int
    name: str


def simulate(start: list[Event], handler: Callable[[Event], list[Event]], limit: int) -> list[str]:
    assert limit > 0, "limit must be positive"

    heap: list[tuple[int, int, Event]] = []
    seq = 0  # scheduling order; breaks ties between events with equal time

    for ev in start:
        heapq.heappush(heap, (ev.time, seq, ev))
        seq += 1

    log: list[str] = []
    taken = 0

    while heap:
        if taken >= limit:
            raise ValueError(f"stopped after {limit} events")

        _, _, ev = heapq.heappop(heap)
        taken += 1
        log.append(f"{ev.time} {ev.name}")

        follow_ups = handler(ev)
        for nxt in follow_ups:
            if nxt.time < ev.time:
                raise ValueError(
                    f"{ev.name} at {ev.time} schedules {nxt.name} at {nxt.time} in the past"
                )
        for nxt in follow_ups:
            heapq.heappush(heap, (nxt.time, seq, nxt))
            seq += 1

    return log


if __name__ == "__main__":
    assert simulate(
        [Event(time=3, name="ping"), Event(time=1, name="boot"), Event(time=8, name="ping")],
        lambda e: [Event(time=e.time + 5, name="pong")] if e.name == "ping" else [],
        10,
    ) == ['1 boot', '3 ping', '8 ping', '8 pong', '13 pong']

    assert simulate(
        [Event(time=0, name="a"), Event(time=0, name="b")],
        lambda e: [Event(time=e.time, name="c"), Event(time=e.time, name="d")] if e.name == "a" else [],
        10,
    ) == ['0 a', '0 b', '0 c', '0 d']

    try:
        simulate(
            [Event(time=2, name="ok"), Event(time=4, name="late")],
            lambda e: [Event(time=e.time - 1, name="oops")] if e.name == "late" else [],
            10,
        )
        raise AssertionError("expected ValueError")
    except ValueError as exc:
        assert str(exc) == "late at 4 schedules oops at 3 in the past"

    try:
        simulate([Event(time=0, name="x")], lambda e: [Event(time=e.time, name="x")], 5)
        raise AssertionError("expected ValueError")
    except ValueError as exc:
        assert str(exc) == "stopped after 5 events"

    print("all tests passed")
