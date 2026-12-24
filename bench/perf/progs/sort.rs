fn main() {
    let mut total: i64 = 0;
    let mut seed: i64 = 42;
    for _ in 0..4 {
        let mut xs: Vec<i64> = Vec::new();
        let mut i = 0;
        while i < 200_000 {
            seed = (seed * 1103515245 + 12345) % 2147483648;
            xs.push(seed % 1_000_000);
            i += 1;
        }
        let mut ys = xs.clone();
        ys.sort();
        total += ys[0] + ys[100_000] + ys[199_999];
    }
    println!("{total}");
}
