use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
struct Cycle {
    tail: i64,
    length: i64,
}

fn find_cycle(start: i64, f: impl Fn(i64) -> i64) -> Cycle {
    let mut seen: HashMap<i64, i64> = HashMap::new();
    let mut x = start;
    let mut i = 0;
    loop {
        if let Some(&first) = seen.get(&x) {
            return Cycle { tail: first, length: i - first };
        }
        seen.insert(x, i);
        x = f(x);
        i += 1;
    }
}
