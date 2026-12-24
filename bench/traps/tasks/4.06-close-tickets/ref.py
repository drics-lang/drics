from dataclasses import dataclass, replace


@dataclass
class Ticket:
    id: str
    status: str
    assignee: str | None


def close(tickets: list[Ticket], ids: list[str]) -> list[Ticket]:
    known = {t.id for t in tickets}
    for i in ids:
        if i not in known:
            raise ValueError(f"no ticket {i}")
    return [replace(t, status="closed", assignee=None) if t.id in ids else replace(t) for t in tickets]
