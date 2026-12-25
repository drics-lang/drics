#[derive(Debug, Clone, PartialEq)]
enum Query {
    Add(i64, i64),
    Assign(i64, i64),
    RangeSum(i64, i64),
}

fn run_queries(n: i64, queries: &[Query]) -> Result<Vec<i64>, String> {
    let n = n as usize;
    let mut tree = vec![0i64; n + 1];
    let mut vals = vec![0i64; n];
    let ok = |i: i64| i >= 0 && (i as usize) < n;
    let pref = |tree: &Vec<i64>, mut i: usize| {
        let mut s = 0;
        while i > 0 {
            s += tree[i];
            i &= i - 1;
        }
        s
    };
    let mut out = Vec::new();
    for (q, query) in queries.iter().enumerate() {
        let (pos, delta) = match *query {
            Query::RangeSum(lo, hi) => {
                if !ok(lo) || !ok(hi) {
                    return Err(format!("bad index at {}", q));
                }
                if lo > hi {
                    return Err(format!("bad range at {}", q));
                }
                out.push(pref(&tree, hi as usize + 1) - pref(&tree, lo as usize));
                continue;
            }
            Query::Add(i, d) => {
                if !ok(i) {
                    return Err(format!("bad index at {}", q));
                }
                (i as usize, d)
            }
            Query::Assign(i, v) => {
                if !ok(i) {
                    return Err(format!("bad index at {}", q));
                }
                (i as usize, v - vals[i as usize])
            }
        };
        vals[pos] += delta;
        let mut k = pos + 1;
        while k <= n {
            tree[k] += delta;
            k += k & k.wrapping_neg();
        }
    }
    Ok(out)
}
