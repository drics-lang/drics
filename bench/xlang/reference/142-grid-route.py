import heapq
from dataclasses import dataclass


@dataclass
class Route:
    cost: int
    moves: str


def _check(grid):
    w = len(grid[0]) if grid else 0
    for row in grid:
        if len(row) != w:
            raise ValueError("ragged grid")
    s = g = 0
    for r, row in enumerate(grid):
        for c, ch in enumerate(row):
            if ch == "S":
                s += 1
            elif ch == "G":
                g += 1
            elif not (ch == "#" or "1" <= ch <= "9"):
                raise ValueError(f"bad cell at {r},{c}")
    if s != 1:
        raise ValueError("need one S")
    if g != 1:
        raise ValueError("need one G")


def _cost(ch):
    return 1 if ch in "SG" else int(ch)


def route_costs(grid: list[str]) -> list[list[int]]:
    _check(grid)
    h, w = len(grid), len(grid[0])
    dist = [[-1] * w for _ in range(h)]
    gr, gc = next((r, c) for r in range(h) for c in range(w) if grid[r][c] == "G")
    dist[gr][gc] = 0
    pq = [(0, gr, gc)]
    while pq:
        d, r, c = heapq.heappop(pq)
        if d > dist[r][c]:
            continue
        nd = d + _cost(grid[r][c])
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            rr, cc = r + dr, c + dc
            if 0 <= rr < h and 0 <= cc < w and grid[rr][cc] != "#":
                if dist[rr][cc] == -1 or nd < dist[rr][cc]:
                    dist[rr][cc] = nd
                    heapq.heappush(pq, (nd, rr, cc))
    return dist


def cheapest_route(grid: list[str]) -> Route:
    dist = route_costs(grid)
    h, w = len(grid), len(grid[0])
    r, c = next((r, c) for r in range(h) for c in range(w) if grid[r][c] == "S")
    if dist[r][c] < 0:
        raise ValueError("no route")
    total = dist[r][c]
    moves = []
    while grid[r][c] != "G":
        for m, dr, dc in (("D", 1, 0), ("L", 0, -1), ("R", 0, 1), ("U", -1, 0)):
            rr, cc = r + dr, c + dc
            if 0 <= rr < h and 0 <= cc < w and dist[rr][cc] >= 0 and \
                    _cost(grid[rr][cc]) + dist[rr][cc] == dist[r][c]:
                moves.append(m)
                r, c = rr, cc
                break
    return Route(total, "".join(moves))
