fn a(i: i64, j: i64) -> f64 {
    1.0 / (((i + j) * (i + j + 1) / 2 + i + 1) as f64)
}

fn mul_av(v: &[f64], n: i64) -> Vec<f64> {
    let mut out = Vec::new();
    for i in 0..n {
        let mut s = 0.0;
        for j in 0..n {
            s += a(i, j) * v[j as usize];
        }
        out.push(s);
    }
    out
}

fn mul_atv(v: &[f64], n: i64) -> Vec<f64> {
    let mut out = Vec::new();
    for i in 0..n {
        let mut s = 0.0;
        for j in 0..n {
            s += a(j, i) * v[j as usize];
        }
        out.push(s);
    }
    out
}

fn main() {
    let n: i64 = std::hint::black_box(150);
    let mut u = vec![1.0; n as usize];
    let mut v = Vec::new();
    for _ in 0..10 {
        v = mul_atv(&mul_av(&u, n), n);
        u = mul_atv(&mul_av(&v, n), n);
    }
    let (mut vbv, mut vv) = (0.0, 0.0);
    for i in 0..n as usize {
        vbv += u[i] * v[i];
        vv += v[i] * v[i];
    }
    println!("{}", (vbv / vv * 1000000000.0) as i64);
}
