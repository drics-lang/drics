const M: i64 = 999_983;

fn fib_mod(n: i64) -> i64 {
    let (mut a, mut b) = (0i64, 1i64);
    for bit in (0..64).rev() {
        let c = a * ((2 * b - a + M) % M) % M;
        let d = (a * a + b * b) % M;
        if (n >> bit) & 1 == 1 {
            a = d;
            b = (c + d) % M;
        } else {
            a = c;
            b = d;
        }
    }
    a
}
