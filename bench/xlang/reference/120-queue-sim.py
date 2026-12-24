from dataclasses import dataclass


@dataclass
class Customer:
    arrive: int
    service: int


@dataclass
class QueueStats:
    total_wait: int
    max_wait: int
    finish: int


def simulate_queue(customers: list[Customer], tellers: int) -> QueueStats:
    if tellers < 1:
        raise ValueError("no tellers")
    for i, c in enumerate(customers):
        if c.arrive < 0 or c.service < 1:
            raise ValueError(f"bad customer {i}")
    order = sorted(range(len(customers)), key=lambda i: (customers[i].arrive, i))
    free = [0] * tellers
    total = longest = finish = 0
    for i in order:
        c = customers[i]
        k = min(range(tellers), key=lambda j: (free[j], j))
        start = max(c.arrive, free[k])
        free[k] = start + c.service
        wait = start - c.arrive
        total += wait
        longest = max(longest, wait)
        finish = max(finish, free[k])
    return QueueStats(total, longest, finish)
