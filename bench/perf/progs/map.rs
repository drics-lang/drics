use std::collections::HashMap;

fn main() {
    let mut m: HashMap<i64, i64> = HashMap::new();
    let mut seed: i64 = 7;
    let mut i: i64 = 0;
    while i < 200_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        m.insert(seed % 1_000_000, i);
        i += 1;
    }
    let (mut hits, mut total) = (0i64, 0i64);
    seed = 7;
    i = 0;
    while i < 200_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        let k = (seed + i % 2) % 1_000_000;
        if let Some(v) = m.get(&k) {
            hits += 1;
            total += v;
        }
        i += 1;
    }
    println!("{} {} {}", m.len(), hits, total);
}
