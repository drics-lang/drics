fn count_islands(grid: &[Vec<i64>]) -> i64 {
    let rows = grid.len();
    let cols = grid.first().map_or(0, |r| r.len());
    let mut seen = vec![vec![false; cols]; rows];
    let mut count = 0;
    for r in 0..rows {
        for c in 0..cols {
            if grid[r][c] != 1 || seen[r][c] {
                continue;
            }
            count += 1;
            seen[r][c] = true;
            let mut stack = vec![(r, c)];
            while let Some((y, x)) = stack.pop() {
                let mut visit = |ny: usize, nx: usize| {
                    if grid[ny][nx] == 1 && !seen[ny][nx] {
                        seen[ny][nx] = true;
                        stack.push((ny, nx));
                    }
                };
                if y > 0 { visit(y - 1, x); }
                if y + 1 < rows { visit(y + 1, x); }
                if x > 0 { visit(y, x - 1); }
                if x + 1 < cols { visit(y, x + 1); }
            }
        }
    }
    count
}
