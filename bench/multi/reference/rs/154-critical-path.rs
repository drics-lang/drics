use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
struct Job {
    name: String,
    days: i64,
    after: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Plan {
    finish: i64,
    path: Vec<String>,
}

// Index by name, start and finish of every job (by position).
fn schedule(jobs: &[Job]) -> Result<(HashMap<String, usize>, Vec<i64>, Vec<i64>), String> {
    for j in jobs {
        assert!(j.days >= 1);
    }
    let mut by = HashMap::new();
    for (i, j) in jobs.iter().enumerate() {
        if by.contains_key(&j.name) {
            return Err(format!("duplicate job {}", j.name));
        }
        by.insert(j.name.clone(), i);
    }
    for j in jobs {
        for a in &j.after {
            if !by.contains_key(a) {
                return Err(format!("unknown job {}", a));
            }
        }
    }
    let n = jobs.len();
    let mut indeg = vec![0; n];
    let mut users = vec![Vec::new(); n];
    for (i, j) in jobs.iter().enumerate() {
        let deps: HashSet<usize> = j.after.iter().map(|a| by[a]).collect();
        indeg[i] = deps.len();
        for d in deps {
            users[d].push(i);
        }
    }
    let mut ready: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut start = vec![0i64; n];
    let mut finish = vec![0i64; n];
    let mut done = 0;
    while let Some(u) = ready.pop() {
        start[u] = jobs[u].after.iter().map(|a| finish[by[a]]).max().unwrap_or(0);
        finish[u] = start[u] + jobs[u].days;
        done += 1;
        for &v in &users[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                ready.push(v);
            }
        }
    }
    if done != n {
        return Err("cycle".to_string());
    }
    Ok((by, start, finish))
}

fn earliest_starts(jobs: &[Job]) -> Result<HashMap<String, i64>, String> {
    let (_, start, _) = schedule(jobs)?;
    Ok(jobs.iter().enumerate().map(|(i, j)| (j.name.clone(), start[i])).collect())
}

fn critical_path(jobs: &[Job]) -> Result<Plan, String> {
    let (by, _, finish) = schedule(jobs)?;
    if jobs.is_empty() {
        return Ok(Plan { finish: 0, path: vec![] });
    }
    let pick = |names: &mut dyn Iterator<Item = usize>| -> usize {
        names.min_by(|&a, &b| finish[b].cmp(&finish[a]).then(jobs[a].name.cmp(&jobs[b].name))).unwrap()
    };
    let mut cur = pick(&mut (0..jobs.len()));
    let total = finish[cur];
    let mut path = vec![jobs[cur].name.clone()];
    while !jobs[cur].after.is_empty() {
        cur = pick(&mut jobs[cur].after.iter().map(|a| by[a]));
        path.push(jobs[cur].name.clone());
    }
    path.reverse();
    Ok(Plan { finish: total, path })
}
