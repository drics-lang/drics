use std::collections::HashMap;

fn histogram(values: &[i64], width: i64) -> HashMap<i64, i64> {
    assert!(width > 0);
    let mut out = HashMap::new();
    for &v in values {
        *out.entry(v.div_euclid(width) * width).or_insert(0) += 1;
    }
    out
}
