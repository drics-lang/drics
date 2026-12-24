fn minstd(seed: i64, count: i64) -> Vec<i64> {
    assert!(seed >= 1 && seed < 2147483647 && count >= 0);
    let mut state = seed;
    (0..count)
        .map(|_| {
            state = state * 48271 % 2147483647;
            state
        })
        .collect()
}
