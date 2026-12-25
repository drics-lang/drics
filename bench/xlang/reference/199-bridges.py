from dataclasses import dataclass


@dataclass
class Link:
    a: int
    b: int


def bridges(n: int, edges: list[Link]) -> list[Link]:
    adj = [[] for _ in range(n)]
    for i, e in enumerate(edges):
        if not (0 <= e.a < n and 0 <= e.b < n):
            raise ValueError(f"bad edge {i}")
        if e.a != e.b:
            adj[e.a].append((e.b, i))
            adj[e.b].append((e.a, i))
    disc = [-1] * n
    low = [0] * n
    t = 0
    out = []
    for root in range(n):
        if disc[root] != -1:
            continue
        disc[root] = low[root] = t
        t += 1
        stack = [(root, -1, 0)]
        while stack:
            v, pe, k = stack[-1]
            if k < len(adj[v]):
                stack[-1] = (v, pe, k + 1)
                w, ei = adj[v][k]
                if ei == pe:
                    continue
                if disc[w] == -1:
                    disc[w] = low[w] = t
                    t += 1
                    stack.append((w, ei, 0))
                else:
                    low[v] = min(low[v], disc[w])
            else:
                stack.pop()
                if stack:
                    u = stack[-1][0]
                    low[u] = min(low[u], low[v])
                    if low[v] > disc[u]:
                        out.append(Link(min(u, v), max(u, v)))
    return sorted(out, key=lambda l: (l.a, l.b))
