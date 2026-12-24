#[derive(Debug, Clone, PartialEq)]
struct Customer {
    arrive: i64,
    service: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct QueueStats {
    total_wait: i64,
    max_wait: i64,
    finish: i64,
}

fn simulate_queue(customers: &[Customer], tellers: i64) -> Result<QueueStats, String> {
    if tellers < 1 {
        return Err("no tellers".to_string());
    }
    if let Some(i) = customers.iter().position(|c| c.arrive < 0 || c.service < 1) {
        return Err(format!("bad customer {}", i));
    }
    let mut order: Vec<usize> = (0..customers.len()).collect();
    order.sort_by_key(|&i| (customers[i].arrive, i));
    let mut free = vec![0i64; tellers as usize];
    let mut stats = QueueStats { total_wait: 0, max_wait: 0, finish: 0 };
    for i in order {
        let c = &customers[i];
        let mut k = 0;
        for j in 1..free.len() {
            if free[j] < free[k] {
                k = j;
            }
        }
        let start = c.arrive.max(free[k]);
        free[k] = start + c.service;
        let wait = start - c.arrive;
        stats.total_wait += wait;
        stats.max_wait = stats.max_wait.max(wait);
        stats.finish = stats.finish.max(free[k]);
    }
    Ok(stats)
}
