use std::collections::HashMap;

fn main() {
    let syl = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"];
    let n = std::hint::black_box(200_000);
    let mut words: Vec<String> = Vec::new();
    let mut seed: i64 = 11;
    for _ in 0..n {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        let r = seed / 65536;
        let c = ((r / 64) % 10) as usize;
        let mut w = syl[(r % 8) as usize].to_string() + syl[((r / 8) % 8) as usize];
        if c < 8 {
            w = w + syl[c];
        }
        words.push(w);
    }
    let text = words.join(" ");
    let mut counts: HashMap<String, i64> = HashMap::new();
    for w in text.split_whitespace() {
        *counts.entry(w.to_string()).or_insert(0) += 1;
    }
    let mut keys: Vec<&String> = counts.keys().collect();
    keys.sort();
    let mut checksum: i64 = 0;
    let mut best: i64 = 0;
    for w in keys {
        let n = counts[w];
        checksum = (checksum * 31 + n) % 1000000007;
        best = best.max(n);
    }
    println!("{} {} {}", counts.len(), best, checksum);
}
