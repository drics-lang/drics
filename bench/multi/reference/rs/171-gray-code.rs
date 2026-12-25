fn gray_code(n: i64) -> Vec<i64> {
    assert!((0..=16).contains(&n));
    (0..(1i64 << n)).map(|i| i ^ (i >> 1)).collect()
}
