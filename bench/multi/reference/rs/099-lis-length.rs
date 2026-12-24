fn lis_length(xs: &[i64]) -> i64 {
    let mut tails: Vec<i64> = Vec::new();
    for &x in xs {
        let i = tails.partition_point(|&t| t < x);
        if i == tails.len() {
            tails.push(x);
        } else {
            tails[i] = x;
        }
    }
    tails.len() as i64
}
