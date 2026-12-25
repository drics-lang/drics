from dataclasses import dataclass


@dataclass
class Edge:
    src: int
    dst: int
    cost: int


def shortest_paths(n: int, edges: list[Edge], source: int) -> list[int | None]:
    if not 0 <= source < n:
        raise ValueError("bad source")
    for i, e in enumerate(edges):
        if not (0 <= e.src < n and 0 <= e.dst < n):
            raise ValueError(f"bad edge {i}")
    dist = [None] * n
    dist[source] = 0
    for _ in range(n - 1):
        changed = False
        for e in edges:
            if dist[e.src] is not None and (dist[e.dst] is None or dist[e.src] + e.cost < dist[e.dst]):
                dist[e.dst] = dist[e.src] + e.cost
                changed = True
        if not changed:
            break
    for e in edges:
        if dist[e.src] is not None and dist[e.src] + e.cost < dist[e.dst]:
            raise ValueError("negative cycle")
    return dist
