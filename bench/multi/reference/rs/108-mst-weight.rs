#[derive(Debug, Clone, PartialEq)]
struct Edge {
    u: i64,
    v: i64,
    w: i64,
}

fn mst_weight(n: i64, edges: &[Edge]) -> Option<i64> {
    // Prim's algorithm on an adjacency matrix of the cheapest edge between each pair.
    let n = n as usize;
    if n == 0 {
        return Some(0);
    }
    let mut cost = vec![vec![i64::MAX; n]; n];
    for e in edges {
        let (a, b) = (e.u as usize, e.v as usize);
        if a != b && e.w < cost[a][b] {
            cost[a][b] = e.w;
            cost[b][a] = e.w;
        }
    }
    let mut in_tree = vec![false; n];
    let mut dist = vec![i64::MAX; n];
    dist[0] = 0;
    let mut total = 0;
    for _ in 0..n {
        let mut u = usize::MAX;
        for i in 0..n {
            if !in_tree[i] && dist[i] != i64::MAX && (u == usize::MAX || dist[i] < dist[u]) {
                u = i;
            }
        }
        if u == usize::MAX {
            return None;
        }
        in_tree[u] = true;
        total += dist[u];
        for v in 0..n {
            if !in_tree[v] && cost[u][v] < dist[v] {
                dist[v] = cost[u][v];
            }
        }
    }
    Some(total)
}
