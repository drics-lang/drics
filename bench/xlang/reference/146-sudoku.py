def _box(r, c):
    return r // 3 * 3 + c // 3


def candidates(rows: list[str], r: int, c: int) -> str:
    assert len(rows) == 9 and all(len(x) == 9 and all(ch in "123456789." for ch in x) for x in rows)
    assert 0 <= r < 9 and 0 <= c < 9
    if rows[r][c] != ".":
        return ""
    used = set()
    for k in range(9):
        used.add(rows[r][k])
        used.add(rows[k][c])
    br, bc = r // 3 * 3, c // 3 * 3
    for i in range(3):
        for j in range(3):
            used.add(rows[br + i][bc + j])
    return "".join(d for d in "123456789" if d not in used)


def solve_sudoku(rows: list[str]) -> list[str]:
    if len(rows) != 9 or any(len(x) != 9 for x in rows):
        raise ValueError("bad shape")
    if any(ch not in "123456789." for x in rows for ch in x):
        raise ValueError("bad character")
    g = [[0 if ch == "." else int(ch) for ch in x] for x in rows]
    rowu = [set() for _ in range(9)]
    colu = [set() for _ in range(9)]
    boxu = [set() for _ in range(9)]
    empty = []
    for r in range(9):
        for c in range(9):
            d = g[r][c]
            if d == 0:
                empty.append((r, c))
                continue
            b = _box(r, c)
            if d in rowu[r] or d in colu[c] or d in boxu[b]:
                raise ValueError("invalid puzzle")
            rowu[r].add(d); colu[c].add(d); boxu[b].add(d)
    # Iterative backtracking over the empty cells in reading order, digits ascending.
    k = 0
    while 0 <= k < len(empty):
        r, c = empty[k]
        b = _box(r, c)
        d = g[r][c]
        if d:
            rowu[r].discard(d); colu[c].discard(d); boxu[b].discard(d)
        d += 1
        while d <= 9 and (d in rowu[r] or d in colu[c] or d in boxu[b]):
            d += 1
        if d <= 9:
            g[r][c] = d
            rowu[r].add(d); colu[c].add(d); boxu[b].add(d)
            k += 1
        else:
            g[r][c] = 0
            k -= 1
    if k < 0:
        raise ValueError("no solution")
    return ["".join(str(d) for d in row) for row in g]
