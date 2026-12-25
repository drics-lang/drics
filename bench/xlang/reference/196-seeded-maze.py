def minstd_next(state: int) -> int:
    assert 1 <= state < 2147483647
    return state * 48271 % 2147483647


def generate_maze(width: int, height: int, seed: int) -> list[str]:
    assert width >= 1 and height >= 1 and width * height <= 10000 and 1 <= seed < 2147483647
    grid = [["#"] * (2 * width + 1) for _ in range(2 * height + 1)]
    seen = [[False] * width for _ in range(height)]
    state = seed
    seen[0][0] = True
    grid[1][1] = " "
    stack = [(0, 0)]
    while stack:
        x, y = stack[-1]
        nb = []
        for dx, dy in ((0, -1), (1, 0), (0, 1), (-1, 0)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < width and 0 <= ny < height and not seen[ny][nx]:
                nb.append((nx, ny))
        if not nb:
            stack.pop()
            continue
        state = minstd_next(state)
        nx, ny = nb[state % len(nb)]
        seen[ny][nx] = True
        grid[2 * ny + 1][2 * nx + 1] = " "
        grid[y + ny + 1][x + nx + 1] = " "
        stack.append((nx, ny))
    return ["".join(r) for r in grid]
