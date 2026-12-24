use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

fn random_below(n: u64) -> u64 {
    // No RNG in std: a freshly keyed RandomState hasher gives random bits.
    let mut h = RandomState::new().build_hasher();
    h.write_u64(n);
    h.finish() % n
}

fn pick_sample(items: &[i64], k: i64) -> Result<Vec<i64>, String> {
    if k < 0 {
        return Err("bad k".to_string());
    }
    if k as usize > items.len() {
        return Err("not enough items".to_string());
    }
    let mut pool = items.to_vec();
    let mut chosen = Vec::new();
    for _ in 0..k {
        let j = random_below(pool.len() as u64) as usize;
        chosen.push(pool.swap_remove(j));
    }
    chosen.sort();
    Ok(chosen)
}
