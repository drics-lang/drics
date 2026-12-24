from dataclasses import dataclass, replace


@dataclass
class Ticket:
    id: str
    status: str
    assignee: str | None


def close(tickets: list[Ticket], ids: list[str]) -> list[Ticket]:
    known = {t.id for t in tickets}
    for tid in ids:
        if tid not in known:
            raise ValueError(f"no ticket {tid}")

    to_close = set(ids)
    result = []
    for t in tickets:
        if t.id in to_close:
            result.append(replace(t, status="closed", assignee=None))
        else:
            result.append(replace(t))
    return result


if __name__ == "__main__":
    def raises(f, msg):
        try:
            f()
        except ValueError as e:
            return str(e) == msg
        return False

    ts = [Ticket("t1", "open", "ann"), Ticket("t2", "open", None),
          Ticket("t3", "closed", None), Ticket("t4", "in progress", "bob")]
    assert close(ts, ["t1"]) == [Ticket("t1", "closed", None), Ticket("t2", "open", None),
                                 Ticket("t3", "closed", None), Ticket("t4", "in progress", "bob")]
    assert raises(lambda: close(ts, ["t9"]), "no ticket t9")
    assert close(ts, []) == [Ticket("t1", "open", "ann"), Ticket("t2", "open", None),
                             Ticket("t3", "closed", None), Ticket("t4", "in progress", "bob")]
    assert ts[0] == Ticket("t1", "open", "ann")
    assert close(ts, ["t3", "t3"])[2] == Ticket("t3", "closed", None)
    print("all tests passed")
