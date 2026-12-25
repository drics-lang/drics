import time
from dataclasses import dataclass


@dataclass
class CacheEntry:
    key: str
    stored_at: int
    ttl: int


def fresh_keys(entries: list[CacheEntry]) -> list[str]:
    now = time.time_ns() // 1_000_000
    for e in entries:
        if e.ttl < 0:
            raise ValueError(f"bad ttl for {e.key}")
        if e.stored_at > now:
            raise ValueError(f"entry {e.key} from the future")
    latest = {}
    for e in entries:
        if e.key not in latest or e.stored_at >= latest[e.key].stored_at:
            latest[e.key] = e
    return sorted(k for k, e in latest.items() if now < e.stored_at + e.ttl)
