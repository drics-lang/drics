fn fib(n: i64) -> i64 {
    if n < 2 {
        return n;
    }
    fib(n - 1) + fib(n - 2)
}

fn main() {
    let n: i64 = std::env::args().nth(1).map_or(27, |s| s.parse().unwrap());
    println!("{}", fib(n));
}
