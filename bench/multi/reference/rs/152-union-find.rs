fn find(parent: &mut [usize], x: usize) -> usize {
    let mut root = x;
    while parent[root] != root {
        root = parent[root];
    }
    let mut x = x;
    while parent[x] != root {
        let nx = parent[x];
        parent[x] = root;
        x = nx;
    }
    root
}

fn run_sets(n: i64, commands: &[String]) -> Result<Vec<String>, String> {
    let nu = n.max(0) as usize;
    let mut parent: Vec<usize> = (0..nu).collect();
    let mut size = vec![1i64; nu];
    let mut sets = n;
    let mut out = Vec::new();
    for (idx, line) in commands.iter().enumerate() {
        let ln = idx + 1;
        let w: Vec<&str> = line.split(' ').collect();
        let arity = match w[0] {
            "union" | "same" => 2,
            "size" => 1,
            "count" => 0,
            _ => return Err(format!("line {}: bad command", ln)),
        };
        if w.len() != arity + 1 {
            return Err(format!("line {}: bad command", ln));
        }
        let mut args = Vec::new();
        for a in &w[1..] {
            if a.is_empty() || a.len() > 9 || !a.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("line {}: bad number", ln));
            }
            let v: i64 = a.parse().unwrap();
            if v >= n {
                return Err(format!("line {}: out of range", ln));
            }
            args.push(v as usize);
        }
        match w[0] {
            "union" => {
                let (mut a, mut b) = (find(&mut parent, args[0]), find(&mut parent, args[1]));
                if a != b {
                    if size[a] < size[b] {
                        std::mem::swap(&mut a, &mut b);
                    }
                    parent[b] = a;
                    size[a] += size[b];
                    sets -= 1;
                }
            }
            "same" => {
                let same = find(&mut parent, args[0]) == find(&mut parent, args[1]);
                out.push(if same { "yes" } else { "no" }.to_string());
            }
            "size" => {
                let r = find(&mut parent, args[0]);
                out.push(size[r].to_string());
            }
            _ => out.push(sets.to_string()),
        }
    }
    Ok(out)
}

fn groups(n: i64, pairs: &[Vec<i64>]) -> Vec<Vec<i64>> {
    assert!(n >= 0);
    for p in pairs {
        assert!(p.len() == 2 && p[0] >= 0 && p[0] < n && p[1] >= 0 && p[1] < n);
    }
    let n = n as usize;
    let mut parent: Vec<usize> = (0..n).collect();
    for p in pairs {
        let (a, b) = (find(&mut parent, p[0] as usize), find(&mut parent, p[1] as usize));
        if a != b {
            parent[a.max(b)] = a.min(b);
        }
    }
    let mut slot = vec![usize::MAX; n];
    let mut out: Vec<Vec<i64>> = Vec::new();
    for v in 0..n {
        let r = find(&mut parent, v);
        if slot[r] == usize::MAX {
            slot[r] = out.len();
            out.push(Vec::new());
        }
        out[slot[r]].push(v as i64);
    }
    out
}
