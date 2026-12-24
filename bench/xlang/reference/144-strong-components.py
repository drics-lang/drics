import heapq


def _check(n, edges):
    assert n >= 0
    for e in edges:
        assert len(e) == 2 and 0 <= e[0] < n and 0 <= e[1] < n


def _comp_ids(n, edges):
    adj = [[] for _ in range(n)]
    for u, v in edges:
        adj[u].append(v)
    index = [-1] * n
    low = [0] * n
    on = [False] * n
    stack, comp, comps = [], [-1] * n, 0
    counter = 0
    for root in range(n):
        if index[root] != -1:
            continue
        work = [(root, 0)]
        index[root] = low[root] = counter; counter += 1
        stack.append(root); on[root] = True
        while work:
            u, i = work[-1]
            if i < len(adj[u]):
                work[-1] = (u, i + 1)
                v = adj[u][i]
                if index[v] == -1:
                    index[v] = low[v] = counter; counter += 1
                    stack.append(v); on[v] = True
                    work.append((v, 0))
                elif on[v]:
                    low[u] = min(low[u], index[v])
            else:
                work.pop()
                if work:
                    p = work[-1][0]
                    low[p] = min(low[p], low[u])
                if low[u] == index[u]:
                    while True:
                        w = stack.pop(); on[w] = False
                        comp[w] = comps
                        if w == u:
                            break
                    comps += 1
    return comp, comps


def _ordered(n, edges):
    comp, k = _comp_ids(n, edges)
    members = [[] for _ in range(k)]
    for v in range(n):
        members[comp[v]].append(v)
    indeg = [0] * k
    out = [set() for _ in range(k)]
    for u, v in edges:
        a, b = comp[u], comp[v]
        if a != b and b not in out[a]:
            out[a].add(b)
            indeg[b] += 1
    pq = [(members[c][0], c) for c in range(k) if indeg[c] == 0]
    heapq.heapify(pq)
    order = []
    while pq:
        _, c = heapq.heappop(pq)
        order.append(c)
        for d in out[c]:
            indeg[d] -= 1
            if indeg[d] == 0:
                heapq.heappush(pq, (members[d][0], d))
    return comp, members, order, out


def strong_components(n: int, edges: list[list[int]]) -> list[list[int]]:
    _check(n, edges)
    _, members, order, _ = _ordered(n, edges)
    return [members[c] for c in order]


def component_links(n: int, edges: list[list[int]]) -> list[list[int]]:
    _check(n, edges)
    comp, members, order, out = _ordered(n, edges)
    pos = {c: i for i, c in enumerate(order)}
    links = sorted([pos[a], pos[b]] for a in range(len(out)) for b in out[a])
    return links
