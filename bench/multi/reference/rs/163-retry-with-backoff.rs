#[derive(Debug, Clone, PartialEq)]
struct Policy {
    max_attempts: i64,
    base_delay: i64,
    max_delay: i64,
    budget: i64,
}

fn retry_calls(call: impl Fn(i64) -> Result<String, String>, policy: &Policy) -> Result<Vec<String>, String> {
    assert!(policy.max_attempts >= 1 && policy.base_delay >= 0 && policy.max_delay >= 0 && policy.budget >= 0);
    let mut log = Vec::new();
    let mut waited: i64 = 0;
    let mut next = policy.base_delay;
    let mut k = 1;
    loop {
        match call(k) {
            Ok(v) => {
                log.push(format!("attempt {}: ok {}", k, v));
                log.push(format!("waited {} ms", waited));
                return Ok(log);
            }
            Err(m) => {
                if m.starts_with("fatal:") {
                    return Err(format!("fatal at attempt {}: {}", k, m));
                }
                if k == policy.max_attempts {
                    return Err(format!("gave up after {} attempts: {}", k, m));
                }
                let d = next.min(policy.max_delay);
                if waited + d > policy.budget {
                    return Err(format!("budget exceeded at attempt {}: {}", k, m));
                }
                log.push(format!("attempt {}: failed {}, retry in {} ms", k, m, d));
                waited += d;
                if next < policy.max_delay {
                    next *= 2;
                }
                k += 1;
            }
        }
    }
}
