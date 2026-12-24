use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Pair {
    left: i64,
    right: i64,
}

fn two_sum(xs: &[i64], target: i64) -> Option<Pair> {
    let mut first: HashMap<i64, i64> = HashMap::new();
    for (j, &x) in xs.iter().enumerate() {
        if let Some(&i) = first.get(&(target - x)) {
            return Some(Pair { left: i, right: j as i64 });
        }
        first.entry(x).or_insert(j as i64);
    }
    None
}
