fn running_apply(xs: &[i64], f: impl Fn(i64, i64) -> i64) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(xs.len());
    for &x in xs {
        let next = match out.last() {
            Some(&prev) => f(prev, x),
            None => x,
        };
        out.push(next);
    }
    out
}
