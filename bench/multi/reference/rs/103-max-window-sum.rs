fn max_window_sum(xs: &[i64], k: i64) -> Option<i64> {
    assert!(k >= 1);
    let k = k as usize;
    if xs.len() < k {
        return None;
    }
    let mut s: i64 = xs[..k].iter().sum();
    let mut best = s;
    for i in k..xs.len() {
        s += xs[i] - xs[i - k];
        best = best.max(s);
    }
    Some(best)
}
