fn fixed_point(f: impl Fn(i64) -> i64, start: i64, limit: i64) -> Option<i64> {
    let mut v = start;
    for _ in 0..limit.max(0) {
        let w = f(v);
        if w == v {
            return Some(v);
        }
        v = w;
    }
    None
}
