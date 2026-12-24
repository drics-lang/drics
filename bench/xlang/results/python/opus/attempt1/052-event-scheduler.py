import heapq
from dataclasses import dataclass
from typing import Callable


@dataclass
class Event:
    time: int
    name: str


def simulate(
    start: list[Event], handler: Callable[[Event], list[Event]], limit: int
) -> list[str]:
    """Run a discrete event simulation and return its log.

    Raises ValueError if a follow-up event lies in the past, or if events are
    still pending after `limit` events have been handled.
    """
    assert limit > 0, "limit must be positive"

    # Entries are (time, sequence number, name, event). The sequence number is
    # unique, so ties on time resolve to scheduling order and names/events are
    # never compared. Time and name are captured when the event is scheduled,
    # so a handler that mutates events cannot corrupt the queue.
    pending: list[tuple[int, int, str, Event]] = [
        (event.time, seq, event.name, event) for seq, event in enumerate(start)
    ]
    heapq.heapify(pending)
    next_seq = len(pending)

    log: list[str] = []
    while pending:
        if len(log) >= limit:
            raise ValueError(f"stopped after {limit} events")
        time, _, name, event = heapq.heappop(pending)
        log.append(f"{time} {name}")
        for follow_up in handler(event):
            if follow_up.time < time:
                raise ValueError(
                    f"{name} at {time} schedules "
                    f"{follow_up.name} at {follow_up.time} in the past"
                )
            heapq.heappush(
                pending, (follow_up.time, next_seq, follow_up.name, follow_up)
            )
            next_seq += 1
    return log


if __name__ == "__main__":
    assert simulate(
        [Event(3, "ping"), Event(1, "boot"), Event(8, "ping")],
        lambda e: [Event(e.time + 5, "pong")] if e.name == "ping" else [],
        10,
    ) == ["1 boot", "3 ping", "8 ping", "8 pong", "13 pong"]

    assert simulate(
        [Event(0, "a"), Event(0, "b")],
        lambda e: [Event(e.time, "c"), Event(e.time, "d")] if e.name == "a" else [],
        10,
    ) == ["0 a", "0 b", "0 c", "0 d"]

    try:
        simulate(
            [Event(2, "ok"), Event(4, "late")],
            lambda e: [Event(e.time - 1, "oops")] if e.name == "late" else [],
            10,
        )
    except ValueError as exc:
        assert str(exc) == "late at 4 schedules oops at 3 in the past"
    else:
        raise AssertionError("expected ValueError")

    try:
        simulate([Event(0, "t")], lambda e: [Event(e.time + 1, "t")], 3)
    except ValueError as exc:
        assert str(exc) == "stopped after 3 events"
    else:
        raise AssertionError("expected ValueError")

    assert simulate([Event(-2, "x")], lambda e: [], 1) == ["-2 x"]
    assert simulate([], lambda e: [], 1) == []

    try:
        simulate([], lambda e: [], 0)
    except AssertionError:
        pass
    else:
        raise RuntimeError("expected AssertionError")

    print("all tests passed")
