fn life(grid: &[String], steps: i64) -> Vec<String> {
    assert!(steps >= 0);
    let mut g: Vec<Vec<bool>> = grid.iter().map(|r| r.chars().map(|c| c == '#').collect()).collect();
    let h = g.len() as i64;
    for _ in 0..steps {
        let old = g.clone();
        for r in 0..h {
            let w = old[r as usize].len() as i64;
            for c in 0..w {
                let mut n = 0;
                for dr in -1..=1i64 {
                    for dc in -1..=1i64 {
                        let (rr, cc) = (r + dr, c + dc);
                        if (dr != 0 || dc != 0) && rr >= 0 && rr < h && cc >= 0 && cc < w && old[rr as usize][cc as usize] {
                            n += 1;
                        }
                    }
                }
                g[r as usize][c as usize] = n == 3 || (old[r as usize][c as usize] && n == 2);
            }
        }
    }
    g.iter().map(|row| row.iter().map(|&b| if b { '#' } else { '.' }).collect()).collect()
}
