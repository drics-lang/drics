from collections import deque


def _flow(n, edges, source, sink):
    assert n >= 2 and 0 <= source < n and 0 <= sink < n and source != sink
    for e in edges:
        assert len(e) == 3 and 0 <= e[0] < n and 0 <= e[1] < n and e[2] >= 0
    to, cap, adj = [], [], [[] for _ in range(n)]
    for u, v, c in edges:
        if u == v:
            continue
        adj[u].append(len(to)); to.append(v); cap.append(c)
        adj[v].append(len(to)); to.append(u); cap.append(0)
    total = 0
    while True:
        prev = [-1] * n
        seen = [False] * n
        seen[source] = True
        q = deque([source])
        while q and not seen[sink]:
            u = q.popleft()
            for e in adj[u]:
                if cap[e] > 0 and not seen[to[e]]:
                    seen[to[e]] = True
                    prev[to[e]] = e
                    q.append(to[e])
        if not seen[sink]:
            return total, seen
        f, v = None, sink
        while v != source:
            e = prev[v]
            f = cap[e] if f is None else min(f, cap[e])
            v = to[e ^ 1]
        v = sink
        while v != source:
            e = prev[v]
            cap[e] -= f
            cap[e ^ 1] += f
            v = to[e ^ 1]
        total += f


def max_flow(n: int, edges: list[list[int]], source: int, sink: int) -> int:
    return _flow(n, edges, source, sink)[0]


def min_cut(n: int, edges: list[list[int]], source: int, sink: int) -> list[int]:
    seen = _flow(n, edges, source, sink)[1]
    return [v for v in range(n) if seen[v]]
