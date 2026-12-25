use std::collections::HashSet;

fn main() {
    let rounds = std::hint::black_box(3);
    let mut seed: i64 = 9;
    let (mut total, mut hits, mut common_sum) = (0usize, 0i64, 0i64);
    for _ in 0..rounds {
        let mut a: HashSet<i64> = HashSet::new();
        let mut b: HashSet<i64> = HashSet::new();
        for _ in 0..40000 {
            seed = (seed * 1103515245 + 12345) % 2147483648;
            a.insert((seed / 16) % 100000);
            seed = (seed * 1103515245 + 12345) % 2147483648;
            b.insert((seed / 16) % 100000);
        }
        let u: HashSet<i64> = a.union(&b).copied().collect();
        let x: HashSet<i64> = a.intersection(&b).copied().collect();
        let d: HashSet<i64> = a.difference(&b).copied().collect();
        total += u.len() + 3 * x.len() + 7 * d.len();
        for v in &x {
            common_sum += v;
        }
        for v in 0..100000 {
            if a.contains(&v) && !b.contains(&v) {
                hits += 1;
            }
        }
    }
    println!("{} {} {}", total, hits, common_sum);
}
