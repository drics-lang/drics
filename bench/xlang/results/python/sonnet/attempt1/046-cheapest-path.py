from __future__ import annotations

import heapq
from dataclasses import dataclass


@dataclass
class Edge:
    from_: int
    to: int
    cost: int


@dataclass
class Route:
    cost: int
    path: list[int]


def cheapest_path(n: int, edges: list[Edge], start: int, goal: int) -> Route | None:
    assert n > 0, "n must be positive"
    assert 0 <= start < n, "start out of range"
    assert 0 <= goal < n, "goal out of range"
    for e in edges:
        assert 0 <= e.from_ < n, "edge source out of range"
        assert 0 <= e.to < n, "edge target out of range"
        assert e.cost >= 0, "edge cost must be non-negative"

    outgoing: list[list[tuple[int, int]]] = [[] for _ in range(n)]
    incoming: list[list[tuple[int, int]]] = [[] for _ in range(n)]
    for e in edges:
        outgoing[e.from_].append((e.to, e.cost))
        incoming[e.to].append((e.from_, e.cost))

    # Dijkstra backwards from goal, ordering by (cost, number of edges).
    best: dict[int, tuple[int, int]] = {goal: (0, 0)}
    queue: list[tuple[int, int, int]] = [(0, 0, goal)]
    while queue:
        cost, hops, node = heapq.heappop(queue)
        if (cost, hops) != best[node]:
            continue
        for prev, weight in incoming[node]:
            candidate = (cost + weight, hops + 1)
            if prev not in best or candidate < best[prev]:
                best[prev] = candidate
                heapq.heappush(queue, (candidate[0], candidate[1], prev))

    if start not in best:
        return None

    # Walk forwards, always taking the smallest node that stays on a best route.
    path = [start]
    node = start
    while node != goal:
        cost, hops = best[node]
        node = min(
            nxt
            for nxt, weight in outgoing[node]
            if nxt in best and best[nxt] == (cost - weight, hops - 1)
        )
        path.append(node)

    return Route(cost=best[start][0], path=path)
