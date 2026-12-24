fn spiral_order(grid: &[Vec<i64>]) -> Result<Vec<i64>, String> {
    let mut out = Vec::new();
    if grid.is_empty() {
        return Ok(out);
    }
    let w = grid[0].len();
    if grid.iter().any(|r| r.len() != w) {
        return Err("ragged grid".to_string());
    }
    if w == 0 {
        return Ok(out);
    }
    let (mut top, mut bottom, mut left, mut right) = (0i64, grid.len() as i64 - 1, 0i64, w as i64 - 1);
    let at = |r: i64, c: i64| grid[r as usize][c as usize];
    while top <= bottom && left <= right {
        for c in left..=right {
            out.push(at(top, c));
        }
        for r in top + 1..=bottom {
            out.push(at(r, right));
        }
        if top < bottom {
            for c in (left..right).rev() {
                out.push(at(bottom, c));
            }
        }
        if left < right {
            for r in (top + 1..bottom).rev() {
                out.push(at(r, left));
            }
        }
        top += 1;
        bottom -= 1;
        left += 1;
        right -= 1;
    }
    Ok(out)
}
