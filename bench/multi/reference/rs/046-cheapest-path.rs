use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, PartialEq)]
struct Edge {
    from: i64,
    to: i64,
    cost: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Route {
    cost: i64,
    path: Vec<i64>,
}

fn cheapest_path(n: i64, edges: &[Edge], start: i64, goal: i64) -> Option<Route> {
    assert!(n > 0);
    assert!(0 <= start && start < n && 0 <= goal && goal < n);
    for e in edges {
        assert!(0 <= e.from && e.from < n && 0 <= e.to && e.to < n && e.cost >= 0);
    }
    let n = n as usize;
    let mut adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    for e in edges {
        adj[e.from as usize].push((e.to as usize, e.cost));
    }
    // Labels (cost, edges, path) compare in exactly the required order.
    let mut best: Vec<Option<(i64, usize, Vec<i64>)>> = vec![None; n];
    let mut heap = BinaryHeap::new();
    let first = (0i64, 0usize, vec![start]);
    best[start as usize] = Some(first.clone());
    heap.push(Reverse(first));
    while let Some(Reverse(label)) = heap.pop() {
        let (cost, len, path) = label.clone();
        let node = *path.last().unwrap() as usize;
        if best[node].as_ref() != Some(&label) {
            continue;
        }
        if node == goal as usize {
            return Some(Route { cost, path });
        }
        for &(to, c) in &adj[node] {
            let mut p = path.clone();
            p.push(to as i64);
            let cand = (cost + c, len + 1, p);
            if best[to].as_ref().map_or(true, |b| cand < *b) {
                best[to] = Some(cand.clone());
                heap.push(Reverse(cand));
            }
        }
    }
    None
}
