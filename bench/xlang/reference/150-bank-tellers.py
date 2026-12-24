import heapq
from dataclasses import dataclass


@dataclass
class Customer:
    arrive: int
    service: int
    vip: bool


@dataclass
class Visit:
    start: int
    teller: int


def _run(tellers, patience, customers):
    assert tellers >= 1 and patience >= 0
    for c in customers:
        assert c.arrive >= 0 and c.service >= 1
    order = sorted(range(len(customers)), key=lambda i: (customers[i].arrive, i))
    free = list(range(tellers))
    busy = []  # (finish, teller)
    vips, regs = [], []  # (arrive, index)
    out = [None] * len(customers)
    used = [0] * tellers
    k = 0
    while k < len(order) or vips or regs:
        t = customers[order[k]].arrive if k < len(order) else None
        if (vips or regs) and busy and (t is None or busy[0][0] < t):
            t = busy[0][0]
        while busy and busy[0][0] <= t:
            heapq.heappush(free, heapq.heappop(busy)[1])
        while k < len(order) and customers[order[k]].arrive == t:
            i = order[k]
            heapq.heappush(vips if customers[i].vip else regs, (customers[i].arrive, i))
            k += 1
        while free and (vips or regs):
            best = None
            if vips:
                best = vips
            if regs and t - regs[0][0] >= patience and (best is None or regs[0] < vips[0]):
                best = regs
            if best is None:
                best = regs
            _, i = heapq.heappop(best)
            tel = heapq.heappop(free)
            out[i] = Visit(t, tel)
            used[tel] += customers[i].service
            heapq.heappush(busy, (t + customers[i].service, tel))
    return out, used


def serve_bank(tellers: int, patience: int, customers: list[Customer]) -> list[Visit]:
    return _run(tellers, patience, customers)[0]


def teller_busy(tellers: int, patience: int, customers: list[Customer]) -> list[int]:
    return _run(tellers, patience, customers)[1]
