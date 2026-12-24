fn allocate(total: i64, weights: &[i64]) -> Vec<i64> {
    assert!(total >= 0, "total must be >= 0");
    assert!(weights.iter().all(|&w| w >= 0), "weights must be >= 0");
    let w_sum: i64 = weights.iter().sum();
    assert!(w_sum > 0, "the weights must not all be 0");
    let (q, r) = (total / w_sum, total % w_sum);
    // total * w = q * W * w + r * w, with r * w < W * W <= 10^12.
    let mut parts = Vec::with_capacity(weights.len());
    let mut rems = Vec::with_capacity(weights.len());
    for &w in weights {
        let rw = r * w;
        parts.push(q * w + rw / w_sum);
        rems.push(rw % w_sum);
    }
    let left = total - parts.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(rems[i]), i));
    for &i in order.iter().take(left as usize) {
        parts[i] += 1;
    }
    assert!(parts.len() == weights.len() && parts.iter().sum::<i64>() == total);
    parts
}
