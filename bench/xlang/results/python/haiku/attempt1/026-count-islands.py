from collections import deque


def count_islands(grid: list[list[int]]) -> int:
    if not grid or not grid[0]:
        return 0

    rows = len(grid)
    cols = len(grid[0])
    visited = [[False] * cols for _ in range(rows)]
    islands = 0

    for r in range(rows):
        for c in range(cols):
            if grid[r][c] == 1 and not visited[r][c]:
                islands += 1
                visited[r][c] = True
                queue = deque([(r, c)])
                while queue:
                    cr, cc = queue.popleft()
                    for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        nr, nc = cr + dr, cc + dc
                        if (
                            0 <= nr < rows
                            and 0 <= nc < cols
                            and grid[nr][nc] == 1
                            and not visited[nr][nc]
                        ):
                            visited[nr][nc] = True
                            queue.append((nr, nc))

    return islands


if __name__ == "__main__":
    assert count_islands([[1, 1, 0], [0, 1, 0], [0, 0, 1]]) == 2
    assert count_islands([]) == 0
    assert count_islands([[0, 0], [0, 0]]) == 0
    assert count_islands([[1]]) == 1
    assert count_islands([[1, 0, 1], [0, 1, 0], [1, 0, 1]]) == 5
    assert count_islands([[1, 1, 1], [1, 1, 1]]) == 1
    assert count_islands([[1, 0, 1, 0, 1]]) == 3
    print("All tests passed.")
