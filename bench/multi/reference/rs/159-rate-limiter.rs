fn rate_limit(times: &[i64], limit: i64, window: i64) -> Result<Vec<bool>, String> {
    assert!(limit >= 1 && window >= 1);
    for i in 1..times.len() {
        if times[i] < times[i - 1] {
            return Err(format!("time goes backwards at index {}", i));
        }
    }
    let mut allowed: Vec<i64> = Vec::new();
    let mut head = 0;
    let mut out = Vec::with_capacity(times.len());
    for &t in times {
        while head < allowed.len() && allowed[head] <= t - window {
            head += 1;
        }
        if ((allowed.len() - head) as i64) < limit {
            allowed.push(t);
            out.push(true);
        } else {
            out.push(false);
        }
    }
    Ok(out)
}

fn check_quota(history: &[i64], limit: i64, window: i64) -> Result<bool, String> {
    assert!(limit >= 1 && window >= 1);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    for i in 1..history.len() {
        if history[i] < history[i - 1] {
            return Err(format!("history not sorted at index {}", i));
        }
    }
    if history.iter().any(|&u| u > now) {
        return Err("history in the future".to_string());
    }
    let n = history.iter().filter(|&&u| now - window < u && u <= now).count() as i64;
    Ok(n < limit)
}
