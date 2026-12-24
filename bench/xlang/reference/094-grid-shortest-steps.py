from collections import deque


def shortest_steps(grid: list[str]) -> int | None:
    h = len(grid)
    w = len(grid[0]) if h else 0
    start = None
    for r in range(h):
        for c in range(w):
            if grid[r][c] == "S":
                start = (r, c)
    dist = {start: 0}
    q = deque([start])
    while q:
        r, c = q.popleft()
        if grid[r][c] == "E":
            return dist[(r, c)]
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nr, nc = r + dr, c + dc
            if 0 <= nr < h and 0 <= nc < w and grid[nr][nc] != "#" and (nr, nc) not in dist:
                dist[(nr, nc)] = dist[(r, c)] + 1
                q.append((nr, nc))
    return None
