from dataclasses import dataclass, replace


@dataclass
class Ticket:
    id: str
    status: str
    assignee: str | None


def close(tickets: list[Ticket], ids: list[str]) -> list[Ticket]:
    known = {ticket.id for ticket in tickets}
    for ticket_id in ids:
        if ticket_id not in known:
            raise ValueError(f"no ticket {ticket_id}")

    wanted = set(ids)
    return [
        replace(ticket, status="closed", assignee=None)
        if ticket.id in wanted
        else replace(ticket)
        for ticket in tickets
    ]
