fn apply_n(f: impl Fn(i64) -> i64, x: i64, n: i64) -> i64 {
    assert!(n >= 0);
    let mut v = x;
    for _ in 0..n {
        v = f(v);
    }
    v
}
