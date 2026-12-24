fn min_coins(coins: &[i64], amount: i64) -> Option<i64> {
    let n = amount as usize;
    let mut best: Vec<Option<i64>> = vec![None; n + 1];
    best[0] = Some(0);
    for a in 1..=n {
        for &c in coins {
            let c = c as usize;
            if c <= a {
                if let Some(p) = best[a - c] {
                    if best[a].map_or(true, |b| p + 1 < b) {
                        best[a] = Some(p + 1);
                    }
                }
            }
        }
    }
    best[n]
}
