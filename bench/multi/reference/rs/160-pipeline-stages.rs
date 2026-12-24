fn run_stages(items: &[String], stage_count: i64, stage: impl Fn(i64, String) -> Result<String, String>, max_failures: i64) -> Result<Vec<String>, String> {
    assert!(stage_count >= 0 && max_failures >= 1);
    let mut values: Vec<String> = items.to_vec();
    let mut failed: Vec<Option<(i64, String)>> = vec![None; items.len()];
    let mut failures = 0;
    for k in 0..stage_count {
        for i in 0..values.len() {
            if failed[i].is_some() {
                continue;
            }
            match stage(k, values[i].clone()) {
                Ok(v) => values[i] = v,
                Err(m) => {
                    failures += 1;
                    if failures == max_failures {
                        return Err(format!("aborted at stage {} on item {}: {}", k, i, m));
                    }
                    failed[i] = Some((k, m));
                }
            }
        }
    }
    Ok(values
        .into_iter()
        .zip(failed)
        .map(|(v, f)| match f {
            None => format!("ok {}", v),
            Some((k, m)) => format!("failed at stage {}: {}", k, m),
        })
        .collect())
}
