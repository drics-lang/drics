fn edit_distance(a: &str, b: &str) -> i64 {
    let xs: Vec<char> = a.chars().collect();
    let ys: Vec<char> = b.chars().collect();
    let mut prev: Vec<i64> = (0..=ys.len() as i64).collect();
    for (i, x) in xs.iter().enumerate() {
        let mut cur = vec![i as i64 + 1; ys.len() + 1];
        for (j, y) in ys.iter().enumerate() {
            let sub = prev[j] + if x == y { 0 } else { 1 };
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[ys.len()]
}
