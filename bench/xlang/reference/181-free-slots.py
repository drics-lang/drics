from dataclasses import dataclass


@dataclass
class Slot:
    start: int
    end: int


def free_slots(busy: list[Slot], day_start: int, day_end: int, min_len: int) -> list[Slot]:
    iv = sorted((max(b.start, day_start), min(b.end, day_end)) for b in busy)
    out = []
    cur = day_start
    for s, e in iv:
        if e <= s:
            continue
        if s > cur and s - cur >= min_len:
            out.append(Slot(cur, s))
        cur = max(cur, e)
    if day_end > cur and day_end - cur >= min_len:
        out.append(Slot(cur, day_end))
    return out
