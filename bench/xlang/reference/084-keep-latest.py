from dataclasses import dataclass


@dataclass
class Event:
    id: str
    ts: int
    payload: str


def keep_latest(events: list[Event]) -> list[Event]:
    latest: dict[str, Event] = {}
    for e in events:
        if e.id not in latest or e.ts >= latest[e.id].ts:
            latest[e.id] = e
    return sorted(latest.values(), key=lambda e: (e.ts, e.id))
