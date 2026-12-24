from dataclasses import dataclass


@dataclass
class Edge:
    u: int
    v: int
    w: int


def mst_weight(n: int, edges: list[Edge]) -> int | None:
    parent = list(range(n))

    def find(x: int) -> int:
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    total, joined = 0, 0
    for e in sorted(edges, key=lambda e: e.w):
        a, b = find(e.u), find(e.v)
        if a != b:
            parent[a] = b
            total += e.w
            joined += 1
    if n > 0 and joined != n - 1:
        return None
    return total
