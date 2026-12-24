use std::collections::HashMap;

const MOD: i64 = 1_000_000_007;

fn ways(k: i64, step: &impl Fn(i64) -> Vec<i64>, memo: &mut HashMap<i64, i64>) -> Result<i64, String> {
    if k == 0 {
        return Ok(1);
    }
    if let Some(&w) = memo.get(&k) {
        return Ok(w);
    }
    let mut total = 0;
    for j in step(k) {
        if j < 0 || j >= k {
            return Err(format!("bad step from {k} to {j}"));
        }
        total = (total + ways(j, step, memo)?) % MOD;
    }
    memo.insert(k, total);
    Ok(total)
}

fn count_paths(n: i64, step: impl Fn(i64) -> Vec<i64>) -> Result<i64, String> {
    ways(n, &step, &mut HashMap::new())
}
