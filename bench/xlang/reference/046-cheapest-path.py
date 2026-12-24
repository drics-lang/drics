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
    assert n > 0
    assert 0 <= start < n and 0 <= goal < n
    for e in edges:
        assert 0 <= e.from_ < n and 0 <= e.to < n and e.cost >= 0
    adj = [[] for _ in range(n)]
    for e in edges:
        adj[e.from_].append((e.to, e.cost))
    best = {}
    heap = [(0, 0, [start])]
    while heap:
        c, k, path = heapq.heappop(heap)
        node = path[-1]
        if node in best:
            continue
        best[node] = (c, k, path)
        if node == goal:
            return Route(c, path)
        for to, w in adj[node]:
            if to not in best:
                heapq.heappush(heap, (c + w, k + 1, path + [to]))
    return None
