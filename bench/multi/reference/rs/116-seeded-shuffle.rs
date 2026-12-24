fn seeded_shuffle(items: &[String], seed: i64) -> Vec<String> {
    assert!(seed >= 1 && seed < 2147483647);
    let mut xs = items.to_vec();
    let mut state = seed;
    for i in (1..xs.len()).rev() {
        state = state * 48271 % 2147483647;
        let j = (state % (i as i64 + 1)) as usize;
        xs.swap(i, j);
    }
    xs
}
