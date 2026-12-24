use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

fn random_below(n: u64) -> u64 {
    // Rust's std has no RNG; RandomState is seeded randomly per instance.
    let mut h = RandomState::new().build_hasher();
    h.write_u64(n);
    h.finish() % n
}

fn roll_dice(count: i64, sides: i64) -> Result<Vec<i64>, String> {
    if count < 0 {
        return Err("bad count".to_string());
    }
    if sides < 1 {
        return Err("bad sides".to_string());
    }
    Ok((0..count).map(|_| 1 + random_below(sides as u64) as i64).collect())
}
