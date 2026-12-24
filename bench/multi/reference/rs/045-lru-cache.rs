use std::collections::{BTreeMap, HashMap};

fn parse_num(w: &str) -> Option<i64> {
    let digits = w.strip_prefix(['+', '-']).unwrap_or(w);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    w.parse().ok()
}

fn lru(capacity: i64, ops: &[String]) -> Result<Vec<i64>, String> {
    assert!(capacity > 0, "capacity must be positive");
    let mut values: HashMap<i64, (i64, u64)> = HashMap::new();
    let mut by_use: BTreeMap<u64, i64> = BTreeMap::new();
    let mut clock = 0u64;
    let mut out = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let n = i + 1;
        let words: Vec<&str> = op.split_whitespace().collect();
        let Some(&cmd) = words.first() else {
            return Err(format!("op {n}: empty op"));
        };
        let want = match cmd {
            "put" => 3,
            "get" => 2,
            _ => return Err(format!("op {n}: unknown command: {cmd}")),
        };
        if words.len() != want {
            return Err(format!("op {n}: wrong number of arguments"));
        }
        let mut nums = Vec::new();
        for w in &words[1..] {
            nums.push(parse_num(w).ok_or_else(|| format!("op {n}: bad number: {w}"))?);
        }
        clock += 1;
        let key = nums[0];
        if cmd == "get" {
            match values.get_mut(&key) {
                Some((v, used)) => {
                    by_use.remove(used);
                    *used = clock;
                    by_use.insert(clock, key);
                    out.push(*v);
                }
                None => out.push(-1),
            }
        } else {
            if let Some((_, used)) = values.get(&key) {
                by_use.remove(used);
            }
            values.insert(key, (nums[1], clock));
            by_use.insert(clock, key);
            if values.len() as i64 > capacity {
                let (_, old) = by_use.pop_first().unwrap();
                values.remove(&old);
            }
        }
    }
    Ok(out)
}
