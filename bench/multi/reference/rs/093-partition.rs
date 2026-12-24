fn partition_by(xs: &[i64], pred: impl Fn(i64) -> bool) -> Vec<Vec<i64>> {
    let (yes, no): (Vec<i64>, Vec<i64>) = xs.iter().partition(|&&x| pred(x));
    vec![yes, no]
}
