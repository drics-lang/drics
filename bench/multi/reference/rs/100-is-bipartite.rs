fn is_bipartite(n: i64, edges: &[Vec<i64>]) -> bool {
    let n = n as usize;
    let mut adj = vec![Vec::new(); n];
    for e in edges {
        let (a, b) = (e[0] as usize, e[1] as usize);
        if a == b {
            return false;
        }
        adj[a].push(b);
        adj[b].push(a);
    }
    let mut colour = vec![-1i8; n];
    for s in 0..n {
        if colour[s] >= 0 {
            continue;
        }
        colour[s] = 0;
        let mut stack = vec![s];
        while let Some(u) = stack.pop() {
            for &v in &adj[u] {
                if colour[v] < 0 {
                    colour[v] = 1 - colour[u];
                    stack.push(v);
                } else if colour[v] == colour[u] {
                    return false;
                }
            }
        }
    }
    true
}
