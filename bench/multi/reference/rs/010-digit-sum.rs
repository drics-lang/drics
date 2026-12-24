fn digit_sum(n: i64) -> i64 {
    let mut m = n.unsigned_abs();
    let mut sum = 0;
    while m > 0 {
        sum += (m % 10) as i64;
        m /= 10;
    }
    assert!(sum >= 0);
    sum
}
