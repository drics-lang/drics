fn main() {
    let xs: Vec<i64> = (0..200_000).collect();
    let mut total: i64 = 0;
    for r in 0..5 {
        let k = r + 3;
        let ys: Vec<i64> = xs.iter().map(|x| x * k + 1).collect();
        let zs: Vec<i64> = ys.into_iter().filter(|y| y % 3 != 0).collect();
        total += zs.iter().fold(0, |acc, z| (acc + z) % 1_000_000_007);
    }
    println!("{total}");
}
