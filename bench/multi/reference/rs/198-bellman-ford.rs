#[derive(Debug, Clone, PartialEq)]
struct Edge {
    src: i64,
    dst: i64,
    cost: i64,
}

fn shortest_paths(n: i64, edges: &[Edge], source: i64) -> Result<Vec<Option<i64>>, String> {
    if source < 0 || source >= n {
        return Err("bad source".to_string());
    }
    for (i, e) in edges.iter().enumerate() {
        if e.src < 0 || e.src >= n || e.dst < 0 || e.dst >= n {
            return Err(format!("bad edge {}", i));
        }
    }
    let mut dist: Vec<Option<i64>> = vec![None; n as usize];
    dist[source as usize] = Some(0);
    for _ in 1..n {
        let mut changed = false;
        for e in edges {
            if let Some(du) = dist[e.src as usize] {
                let c = du + e.cost;
                if dist[e.dst as usize].map_or(true, |dv| c < dv) {
                    dist[e.dst as usize] = Some(c);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for e in edges {
        if let (Some(du), Some(dv)) = (dist[e.src as usize], dist[e.dst as usize]) {
            if du + e.cost < dv {
                return Err("negative cycle".to_string());
            }
        }
    }
    Ok(dist)
}
