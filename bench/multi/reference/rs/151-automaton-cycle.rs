use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Repeat {
    start: i64,
    period: i64,
}

fn check(rule: i64, cells: &str) {
    assert!((0..=255).contains(&rule) && !cells.is_empty() && cells.chars().all(|c| c == '#' || c == '.'));
}

fn step(rule: i64, b: &[u8]) -> Vec<u8> {
    let n = b.len();
    (0..n)
        .map(|i| {
            let on = |k: usize| (b[k] == b'#') as i64;
            let k = 4 * on((i + n - 1) % n) + 2 * on(i) + on((i + 1) % n);
            if rule >> k & 1 == 1 { b'#' } else { b'.' }
        })
        .collect()
}

fn next_row(rule: i64, cells: &str) -> String {
    check(rule, cells);
    String::from_utf8(step(rule, cells.as_bytes())).unwrap()
}

fn find_repeat(rule: i64, cells: &str) -> Repeat {
    check(rule, cells);
    let mut seen: HashMap<Vec<u8>, i64> = HashMap::new();
    let mut row = cells.as_bytes().to_vec();
    let mut g = 0;
    loop {
        if let Some(&s) = seen.get(&row) {
            return Repeat { start: s, period: g - s };
        }
        let next = step(rule, &row);
        seen.insert(row, g);
        row = next;
        g += 1;
    }
}
