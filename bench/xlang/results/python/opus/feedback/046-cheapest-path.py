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

    if start == goal:
        return Route(cost=0, path=[start])

    outgoing: list[list[tuple[int, int]]] = [[] for _ in range(n)]
    incoming: list[list[tuple[int, int]]] = [[] for _ in range(n)]
    for e in edges:
        outgoing[e.from_].append((e.to, e.cost))
        incoming[e.to].append((e.from_, e.cost))

    # Dijkstra from the goal over reversed edges:
    # best[v] = smallest (cost, edge count) of any route from v to goal.
    best: list[tuple[int, int] | None] = [None] * n
    best[goal] = (0, 0)
    heap: list[tuple[int, int, int]] = [(0, 0, goal)]
    while heap:
        cost, hops, node = heapq.heappop(heap)
        if best[node] != (cost, hops):
            continue  # stale entry
        for prev, weight in incoming[node]:
            candidate = (cost + weight, hops + 1)
            current = best[prev]
            if current is None or candidate < current:
                best[prev] = candidate
                heapq.heappush(heap, (candidate[0], candidate[1], prev))

    total = best[start]
    if total is None:
        return None

    # Walk forward, always taking the smallest next node that stays optimal.
    # The remaining edge count drops by one each step, so this terminates.
    path = [start]
    node = start
    cost, hops = total
    while hops > 0:
        node, cost = min(
            (to, cost - weight)
            for to, weight in outgoing[node]
            if best[to] == (cost - weight, hops - 1)
        )
        hops -= 1
        path.append(node)

    return Route(cost=total[0], path=path)


if __name__ == "__main__":
    assert cheapest_path(
        4,
        [Edge(0, 1, 1), Edge(1, 3, 1), Edge(0, 2, 5), Edge(2, 3, 1), Edge(0, 3, 7)],
        0,
        3,
    ) == Route(cost=2, path=[0, 1, 3])
    assert cheapest_path(
        3, [Edge(0, 1, 2), Edge(1, 2, 2), Edge(0, 2, 4)], 0, 2
    ) == Route(cost=4, path=[0, 2])
    assert cheapest_path(3, [Edge(0, 1, 1), Edge(1, 0, 1)], 0, 2) is None
    assert cheapest_path(1, [Edge(0, 0, 0)], 0, 0) == Route(cost=0, path=[0])
    assert cheapest_path(
        4, [Edge(0, 2, 0), Edge(2, 3, 0), Edge(0, 1, 0), Edge(1, 3, 0), Edge(1, 1, 0)], 0, 3
    ) == Route(cost=0, path=[0, 1, 3])
    print("ok")
