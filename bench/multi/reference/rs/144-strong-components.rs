use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

fn check(n: i64, edges: &[Vec<i64>]) {
    assert!(n >= 0);
    for e in edges {
        assert!(e.len() == 2 && e[0] >= 0 && e[0] < n && e[1] >= 0 && e[1] < n);
    }
}

// Returns the components in the required order and the set of links between their positions.
fn analyse(n: i64, edges: &[Vec<i64>]) -> (Vec<Vec<i64>>, BTreeSet<(usize, usize)>) {
    check(n, edges);
    let n = n as usize;
    let mut adj = vec![Vec::new(); n];
    for e in edges {
        adj[e[0] as usize].push(e[1] as usize);
    }
    // Iterative Tarjan.
    let mut index = vec![usize::MAX; n];
    let mut low = vec![0; n];
    let mut on = vec![false; n];
    let mut stack = Vec::new();
    let mut comp = vec![usize::MAX; n];
    let mut k = 0;
    let mut counter = 0;
    for root in 0..n {
        if index[root] != usize::MAX {
            continue;
        }
        let mut work = vec![(root, 0usize)];
        index[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root);
        on[root] = true;
        while let Some(&mut (u, ref mut i)) = work.last_mut() {
            if *i < adj[u].len() {
                let v = adj[u][*i];
                *i += 1;
                if index[v] == usize::MAX {
                    index[v] = counter;
                    low[v] = counter;
                    counter += 1;
                    stack.push(v);
                    on[v] = true;
                    work.push((v, 0));
                } else if on[v] {
                    low[u] = low[u].min(index[v]);
                }
            } else {
                work.pop();
                if let Some(&(p, _)) = work.last() {
                    low[p] = low[p].min(low[u]);
                }
                if low[u] == index[u] {
                    loop {
                        let w = stack.pop().unwrap();
                        on[w] = false;
                        comp[w] = k;
                        if w == u {
                            break;
                        }
                    }
                    k += 1;
                }
            }
        }
    }
    let mut members = vec![Vec::new(); k];
    for v in 0..n {
        members[comp[v]].push(v as i64);
    }
    let mut out: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); k];
    let mut indeg = vec![0; k];
    for e in edges {
        let (a, b) = (comp[e[0] as usize], comp[e[1] as usize]);
        if a != b && out[a].insert(b) {
            indeg[b] += 1;
        }
    }
    let mut pq = BinaryHeap::new();
    for c in 0..k {
        if indeg[c] == 0 {
            pq.push(Reverse((members[c][0], c)));
        }
    }
    let mut pos = vec![0; k];
    let mut order = Vec::new();
    while let Some(Reverse((_, c))) = pq.pop() {
        pos[c] = order.len();
        order.push(c);
        for &d in &out[c] {
            indeg[d] -= 1;
            if indeg[d] == 0 {
                pq.push(Reverse((members[d][0], d)));
            }
        }
    }
    let mut links = BTreeSet::new();
    for a in 0..k {
        for &b in &out[a] {
            links.insert((pos[a], pos[b]));
        }
    }
    (order.into_iter().map(|c| members[c].clone()).collect(), links)
}

fn strong_components(n: i64, edges: &[Vec<i64>]) -> Vec<Vec<i64>> {
    analyse(n, edges).0
}

fn component_links(n: i64, edges: &[Vec<i64>]) -> Vec<Vec<i64>> {
    analyse(n, edges).1.into_iter().map(|(a, b)| vec![a as i64, b as i64]).collect()
}
