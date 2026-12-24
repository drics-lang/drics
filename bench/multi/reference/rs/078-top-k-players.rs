use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Score {
    name: String,
    points: i64,
    time: i64,
}

fn top_k(scores: &[Score], k: i64) -> Vec<String> {
    let mut best: HashMap<&str, (i64, i64)> = HashMap::new();
    for s in scores {
        let key = (-s.points, s.time);
        let e = best.entry(s.name.as_str()).or_insert(key);
        if key < *e {
            *e = key;
        }
    }
    let mut ranked: Vec<((i64, i64), &str)> = best.into_iter().map(|(n, k)| (k, n)).collect();
    ranked.sort();
    ranked.into_iter().take(k.max(0) as usize).map(|(_, n)| n.to_string()).collect()
}
