from dataclasses import dataclass


@dataclass
class Entry:
    category: str
    amount: int


def group_by_category(entries: list[Entry]) -> dict[str, list[int]]:
    out: dict[str, list[int]] = {}
    for e in entries:
        out.setdefault(e.category, []).append(e.amount)
    return out

