use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

fn random_below(n: u64) -> u64 {
    let mut h = RandomState::new().build_hasher();
    h.write_u64(n);
    h.finish() % n
}

fn weighted_choice(items: &[String], weights: &[i64]) -> Result<String, String> {
    if items.len() != weights.len() {
        return Err("length mismatch".to_string());
    }
    if items.is_empty() {
        return Err("no items".to_string());
    }
    if let Some(i) = weights.iter().position(|&w| w < 0) {
        return Err(format!("negative weight at {}", i));
    }
    let total: i64 = weights.iter().sum();
    if total == 0 {
        return Err("zero total".to_string());
    }
    let mut r = random_below(total as u64) as i64;
    for (it, &w) in items.iter().zip(weights) {
        if r < w {
            return Ok(it.clone());
        }
        r -= w;
    }
    unreachable!()
}
