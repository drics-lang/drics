from __future__ import annotations

import heapq
from dataclasses import dataclass
from typing import Callable


@dataclass
class Event:
    time: int
    name: str


def simulate(start: list[Event], handler: Callable[[Event], list[Event]], limit: int) -> list[str]:
    """Run a discrete event simulation and return its log.

    Raises ValueError if an event schedules a follow-up in the past, or if
    events are still pending after `limit` events have been handled.
    """
    assert limit > 0, "limit must be positive"

    # The sequence number breaks ties by scheduling order.
    pending = [(event.time, seq, event) for seq, event in enumerate(start)]
    heapq.heapify(pending)
    next_seq = len(pending)
    log: list[str] = []

    while pending:
        if len(log) >= limit:
            raise ValueError(f"stopped after {limit} events")

        time, _, event = heapq.heappop(pending)
        name = event.name
        log.append(f"{time} {name}")

        for follow_up in handler(event):
            if follow_up.time < time:
                raise ValueError(
                    f"{name} at {time} schedules "
                    f"{follow_up.name} at {follow_up.time} in the past"
                )
            heapq.heappush(pending, (follow_up.time, next_seq, follow_up))
            next_seq += 1

    return log
