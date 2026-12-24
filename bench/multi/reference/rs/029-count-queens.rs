fn count_queens(n: i64) -> i64 {
    assert!((0..=8).contains(&n), "n must be between 0 and 8");
    fn place(row: usize, n: usize, cols: &mut Vec<bool>, d1: &mut Vec<bool>, d2: &mut Vec<bool>) -> i64 {
        if row == n {
            return 1;
        }
        let mut total = 0;
        for c in 0..n {
            let (a, b) = (row + c, row + n - c);
            if cols[c] || d1[a] || d2[b] {
                continue;
            }
            cols[c] = true;
            d1[a] = true;
            d2[b] = true;
            total += place(row + 1, n, cols, d1, d2);
            cols[c] = false;
            d1[a] = false;
            d2[b] = false;
        }
        total
    }
    let n = n as usize;
    place(0, n, &mut vec![false; n], &mut vec![false; 2 * n + 1], &mut vec![false; 2 * n + 1])
}
