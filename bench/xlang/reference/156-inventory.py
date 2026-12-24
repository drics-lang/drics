from collections import deque
from dataclasses import dataclass


@dataclass
class Report:
    sold: int
    lost: int
    spoiled: int
    orders: int
    stock: int


def _run(start, reorder_at, up_to, lead, shelf, demand):
    assert start >= 0 and 0 <= reorder_at < up_to and lead >= 1 and shelf >= 1
    assert all(d >= 0 for d in demand)
    batches = deque()  # [arrival day, quantity], oldest first
    if start > 0:
        batches.append([0, start])
    due = {}
    on_order = 0
    stock = start
    sold = lost = spoiled = orders = 0
    levels = []
    for d, want in enumerate(demand):
        while batches and batches[0][0] <= d - shelf:
            spoiled += batches[0][1]
            stock -= batches[0][1]
            batches.popleft()
        if d in due:
            q = due.pop(d)
            batches.append([d, q])
            stock += q
            on_order -= q
        take = min(want, stock)
        sold += take
        lost += want - take
        stock -= take
        while take > 0:
            if batches[0][1] <= take:
                take -= batches[0][1]
                batches.popleft()
            else:
                batches[0][1] -= take
                take = 0
        if stock + on_order <= reorder_at:
            q = up_to - stock - on_order
            due[d + lead] = due.get(d + lead, 0) + q
            on_order += q
            orders += 1
        levels.append(stock)
    return Report(sold, lost, spoiled, orders, stock), levels


def run_stock(start: int, reorder_at: int, up_to: int, lead: int, shelf: int, demand: list[int]) -> Report:
    return _run(start, reorder_at, up_to, lead, shelf, demand)[0]


def stock_by_day(start: int, reorder_at: int, up_to: int, lead: int, shelf: int, demand: list[int]) -> list[int]:
    return _run(start, reorder_at, up_to, lead, shelf, demand)[1]
