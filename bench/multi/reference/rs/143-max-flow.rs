use std::collections::VecDeque;

fn run(n: i64, edges: &[Vec<i64>], source: i64, sink: i64) -> (i64, Vec<bool>) {
    assert!(n >= 2 && source >= 0 && source < n && sink >= 0 && sink < n && source != sink);
    for e in edges {
        assert!(e.len() == 3 && e[0] >= 0 && e[0] < n && e[1] >= 0 && e[1] < n && e[2] >= 0);
    }
    let n = n as usize;
    let (s, t) = (source as usize, sink as usize);
    let mut to = Vec::new();
    let mut cap = Vec::new();
    let mut adj = vec![Vec::new(); n];
    for e in edges {
        let (u, v) = (e[0] as usize, e[1] as usize);
        if u == v {
            continue;
        }
        adj[u].push(to.len());
        to.push(v);
        cap.push(e[2]);
        adj[v].push(to.len());
        to.push(u);
        cap.push(0);
    }
    let mut total = 0;
    loop {
        let mut prev = vec![usize::MAX; n];
        let mut seen = vec![false; n];
        seen[s] = true;
        let mut q = VecDeque::from([s]);
        while let Some(u) = q.pop_front() {
            if seen[t] {
                break;
            }
            for &e in &adj[u] {
                if cap[e] > 0 && !seen[to[e]] {
                    seen[to[e]] = true;
                    prev[to[e]] = e;
                    q.push_back(to[e]);
                }
            }
        }
        if !seen[t] {
            return (total, seen);
        }
        let mut f = i64::MAX;
        let mut v = t;
        while v != s {
            let e = prev[v];
            f = f.min(cap[e]);
            v = to[e ^ 1];
        }
        v = t;
        while v != s {
            let e = prev[v];
            cap[e] -= f;
            cap[e ^ 1] += f;
            v = to[e ^ 1];
        }
        total += f;
    }
}

fn max_flow(n: i64, edges: &[Vec<i64>], source: i64, sink: i64) -> i64 {
    run(n, edges, source, sink).0
}

fn min_cut(n: i64, edges: &[Vec<i64>], source: i64, sink: i64) -> Vec<i64> {
    let seen = run(n, edges, source, sink).1;
    (0..n).filter(|&v| seen[v as usize]).collect()
}
