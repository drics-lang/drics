use std::collections::VecDeque;

fn shortest_steps(grid: &[String]) -> Option<i64> {
    let cells: Vec<Vec<u8>> = grid.iter().map(|r| r.as_bytes().to_vec()).collect();
    let h = cells.len();
    if h == 0 {
        return None;
    }
    let w = cells[0].len();
    let mut dist = vec![vec![-1i64; w]; h];
    let mut q = VecDeque::new();
    for r in 0..h {
        for c in 0..w {
            if cells[r][c] == b'S' {
                dist[r][c] = 0;
                q.push_back((r, c));
            }
        }
    }
    while let Some((r, c)) = q.pop_front() {
        if cells[r][c] == b'E' {
            return Some(dist[r][c]);
        }
        let steps: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for (dr, dc) in steps {
            let nr = r as i64 + dr;
            let nc = c as i64 + dc;
            if nr < 0 || nc < 0 || nr >= h as i64 || nc >= w as i64 {
                continue;
            }
            let (nr, nc) = (nr as usize, nc as usize);
            if cells[nr][nc] != b'#' && dist[nr][nc] < 0 {
                dist[nr][nc] = dist[r][c] + 1;
                q.push_back((nr, nc));
            }
        }
    }
    None
}
