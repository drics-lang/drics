fn find(parent: &mut Vec<usize>, mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

fn count_components(n: i64, edges: &[Vec<i64>]) -> i64 {
    let mut parent: Vec<usize> = (0..n as usize).collect();
    let mut comps = n;
    for e in edges {
        let a = find(&mut parent, e[0] as usize);
        let b = find(&mut parent, e[1] as usize);
        if a != b {
            parent[a] = b;
            comps -= 1;
        }
    }
    comps
}
