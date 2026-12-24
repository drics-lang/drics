def count_islands(grid: list[list[int]]) -> int:
    """Count groups of horizontally or vertically connected land cells (1s)."""
    if not grid or not grid[0]:
        return 0

    rows, cols = len(grid), len(grid[0])
    seen = set()
    count = 0

    for r in range(rows):
        for c in range(cols):
            if grid[r][c] != 1 or (r, c) in seen:
                continue
            count += 1
            seen.add((r, c))
            stack = [(r, c)]
            while stack:
                y, x = stack.pop()
                for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
                    if (0 <= ny < rows and 0 <= nx < cols
                            and grid[ny][nx] == 1 and (ny, nx) not in seen):
                        seen.add((ny, nx))
                        stack.append((ny, nx))

    return count


if __name__ == "__main__":
    assert count_islands([[1, 1, 0], [0, 1, 0], [0, 0, 1]]) == 2
    assert count_islands([]) == 0
    assert count_islands([[]]) == 0
    assert count_islands([[0, 0], [0, 0]]) == 0
