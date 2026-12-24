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

    adj: list[list[tuple[int, int]]] = [[] for _ in range(n)]
    for e in edges:
        assert 0 <= e.from_ < n, "edge source out of range"
        assert 0 <= e.to < n, "edge target out of range"
        assert e.cost >= 0, "edge cost must be non-negative"
        adj[e.from_].append((e.to, e.cost))

    if start == goal:
        return Route(cost=0, path=[start])

    # Labels are ordered by (total cost, number of nodes, path lexicographically).
    # This order is preserved under appending edges, so Dijkstra on full labels
    # yields the exact required tie-breaking.
    done = [False] * n
    heap: list[tuple[int, int, tuple[int, ...]]] = [(0, 1, (start,))]

    while heap:
        cost, length, path = heapq.heappop(heap)
        node = path[-1]
        if done[node]:
            continue
        done[node] = True
        if node == goal:
            return Route(cost=cost, path=list(path))
        for to, c in adj[node]:
            if not done[to]:
                heapq.heappush(heap, (cost + c, length + 1, path + (to,)))

    return None


if __name__ == "__main__":
    assert cheapest_path(
        4,
        [
            Edge(from_=0, to=1, cost=1),
            Edge(from_=1, to=3, cost=1),
            Edge(from_=0, to=2, cost=5),
            Edge(from_=2, to=3, cost=1),
            Edge(from_=0, to=3, cost=7),
        ],
        0,
        3,
    ) == Route(cost=2, path=[0, 1, 3])

    assert cheapest_path(
        3,
        [
            Edge(from_=0, to=1, cost=2),
            Edge(from_=1, to=2, cost=2),
            Edge(from_=0, to=2, cost=4),
        ],
        0,
        2,
    ) == Route(cost=4, path=[0, 2])

    assert cheapest_path(
        3,
        [
            Edge(from_=0, to=1, cost=1),
            Edge(from_=1, to=0, cost=1),
        ],
        0,
        2,
    ) is None

    print("all tests passed")
