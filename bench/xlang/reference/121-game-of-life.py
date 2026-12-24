def life(grid: list[str], steps: int) -> list[str]:
    assert steps >= 0
    g = [list(row) for row in grid]
    h = len(g)
    for _ in range(steps):
        new = []
        for r in range(h):
            w = len(g[r])
            row = []
            for c in range(w):
                n = 0
                for dr in (-1, 0, 1):
                    for dc in (-1, 0, 1):
                        if (dr or dc) and 0 <= r + dr < h and 0 <= c + dc < w and g[r + dr][c + dc] == "#":
                            n += 1
                alive = g[r][c] == "#"
                row.append("#" if n == 3 or (alive and n == 2) else ".")
            new.append(row)
        g = new
    return ["".join(row) for row in g]
