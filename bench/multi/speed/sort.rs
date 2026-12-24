fn main() {
    let mut xs: Vec<i64> = Vec::with_capacity(200_000);
    let mut x: i64 = 12345;
    for _ in 0..200_000 {
        x = x * 48271 % 2147483647;
        xs.push(x);
    }
    xs.sort();
    println!("{} {} {}", xs[0], xs[100_000], xs[199_999]);
}
