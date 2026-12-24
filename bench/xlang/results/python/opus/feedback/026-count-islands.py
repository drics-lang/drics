def count_islands(grid: list[list[int]]) -> int:
    """Count groups of horizontally/vertically connected land cells (1s)."""
    if not grid or not grid[0]:
        return 0

    rows, cols = len(grid), len(grid[0])
    seen = [[False] * cols for _ in range(rows)]
    count = 0

    for r in range(rows):
        for c in range(cols):
            if grid[r][c] != 1 or seen[r][c]:
                continue
            count += 1
            seen[r][c] = True
            stack = [(r, c)]
            while stack:
                y, x = stack.pop()
                for ny, nx in ((y - 1, x), (y + 1, x), (y, x - 1), (y, x + 1)):
                    if (
                        0 <= ny < rows
                        and 0 <= nx < cols
                        and grid[ny][nx] == 1
                        and not seen[ny][nx]
                    ):
                        seen[ny][nx] = True
                        stack.append((ny, nx))

    return count


if __name__ == "__main__":
    assert count_islands([[1, 1, 0], [0, 1, 0], [0, 0, 1]]) == 2
    assert count_islands([]) == 0
    assert count_islands([[]]) == 0
    assert count_islands([[0, 0], [0, 0]]) == 0
    assert count_islands([[1]]) == 1
    assert count_islands([[1, 0], [0, 1]]) == 2
    assert count_islands([[1, 1, 1], [1, 0, 1], [1, 1, 1]]) == 1
    assert count_islands([[1, 0, 1, 0, 1]]) == 3
    assert count_islands([[1] * 300 for _ in range(300)]) == 1

    original = [[1, 0], [1, 1]]
    count_islands(original)
    assert original == [[1, 0], [1, 1]]
    print("All tests passed.")
