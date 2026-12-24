use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
struct Job {
    name: String,
    deps: Vec<String>,
}

fn build_order(jobs: &[Job]) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    for j in jobs {
        if !seen.insert(j.name.as_str()) {
            return Err(format!("duplicate job: {}", j.name));
        }
    }
    for j in jobs {
        for d in &j.deps {
            if !seen.contains(d.as_str()) {
                return Err(format!("unknown dependency: {} of {}", d, j.name));
            }
        }
    }
    let mut waiting: HashMap<&str, usize> = HashMap::new();
    let mut users: HashMap<&str, Vec<&str>> = HashMap::new();
    for j in jobs {
        let deps: HashSet<&str> = j.deps.iter().map(|d| d.as_str()).collect();
        waiting.insert(&j.name, deps.len());
        for d in deps {
            users.entry(d).or_default().push(&j.name);
        }
    }
    let mut ready: BTreeSet<&str> = waiting.iter().filter(|(_, &n)| n == 0).map(|(&k, _)| k).collect();
    let mut order = Vec::new();
    while let Some(name) = ready.pop_first() {
        order.push(name.to_string());
        for &u in users.get(name).into_iter().flatten() {
            let n = waiting.get_mut(u).unwrap();
            *n -= 1;
            if *n == 0 {
                ready.insert(u);
            }
        }
    }
    if order.len() < jobs.len() {
        let placed: HashSet<&str> = order.iter().map(|s| s.as_str()).collect();
        let mut left: Vec<&str> = jobs.iter().map(|j| j.name.as_str()).filter(|n| !placed.contains(n)).collect();
        left.sort();
        return Err(format!("cannot order: {}", left.join(", ")));
    }
    Ok(order)
}
