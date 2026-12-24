fn count_in_range(xs: &[i64], lo: i64, hi: i64) -> i64 {
    if lo > hi {
        return 0;
    }
    (xs.partition_point(|&x| x <= hi) - xs.partition_point(|&x| x < lo)) as i64
}
