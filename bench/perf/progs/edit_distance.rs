fn generate(n: usize, seed0: i64) -> String {
    let letters = ["a", "c", "g", "t"];
    let mut parts: Vec<&str> = Vec::new();
    let mut seed = seed0;
    for _ in 0..n {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        parts.push(letters[((seed / 65536) % 4) as usize]);
    }
    parts.join("")
}

fn main() {
    let a = generate(std::hint::black_box(900), 1).into_bytes();
    let b = generate(std::hint::black_box(850), 2).into_bytes();
    let n = a.len();
    let m = b.len();
    let mut table: Vec<Vec<i64>> = vec![(0..=m as i64).collect()];
    for i in 1..=n {
        let prev = &table[i - 1];
        let mut row: Vec<i64> = vec![i as i64];
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            row.push((prev[j] + 1).min(row[j - 1] + 1).min(prev[j - 1] + cost));
        }
        table.push(row);
    }
    let mut checksum: i64 = 0;
    for i in 0..=n {
        checksum = (checksum * 31 + table[i][m]) % 1000000007;
    }
    println!("{} {}", table[n][m], checksum);
}
