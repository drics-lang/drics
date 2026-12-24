from dataclasses import dataclass, replace


@dataclass
class Ticket:
    id: str
    status: str
    assignee: str | None


def close(tickets: list[Ticket], ids: list[str]) -> list[Ticket]:
    known = {t.id for t in tickets}
    for ticket_id in ids:
        if ticket_id not in known:
            raise ValueError(f"no ticket {ticket_id}")
    to_close = set(ids)
    # Copy every ticket so the result shares no mutable state with the input.
    return [
        replace(t, status="closed", assignee=None) if t.id in to_close else replace(t)
        for t in tickets
    ]


if __name__ == "__main__":
    def sample() -> list[Ticket]:
        return [
            Ticket("t1", "open", "ann"),
            Ticket("t2", "open", None),
            Ticket("t3", "closed", None),
            Ticket("t4", "in progress", "bob"),
        ]

    ts = sample()
    assert close(ts, ["t1", "t1", "t3"]) == [
        Ticket("t1", "closed", None),
        Ticket("t2", "open", None),
        Ticket("t3", "closed", None),
        Ticket("t4", "in progress", "bob"),
    ]
    assert ts == sample()

    result = close(ts, [])
    assert result == ts and result is not ts

    try:
        close(ts, ["t1", "t9", "t8"])
    except ValueError as e:
        assert str(e) == "no ticket t9"
    else:
        raise AssertionError("expected ValueError")
    assert ts == sample()
