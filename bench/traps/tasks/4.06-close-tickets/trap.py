from dataclasses import dataclass


@dataclass
class Ticket:
    id: str
    status: str
    assignee: str | None


def close(tickets: list[Ticket], ids: list[str]) -> list[Ticket]:
    out = list(tickets)
    by_id = {t.id: t for t in out}
    for i in ids:
        if i not in by_id:
            raise ValueError(f"no ticket {i}")
        by_id[i].status = "closed"
        by_id[i].assignee = None
    return out
