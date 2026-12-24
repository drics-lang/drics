use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

fn run(capacity: i64, ops: &[String]) -> (Vec<i64>, Vec<i64>) {
    assert!(capacity >= 1);
    // key -> (value, count, last use)
    let mut cache: HashMap<i64, (i64, i64, usize)> = HashMap::new();
    let mut heap: BinaryHeap<Reverse<(i64, usize, i64)>> = BinaryHeap::new();
    let mut out = Vec::new();
    for (t, op) in ops.iter().enumerate() {
        let w: Vec<&str> = op.split_whitespace().collect();
        let k: i64 = w[1].parse().unwrap();
        if w[0] == "get" {
            match cache.get_mut(&k) {
                None => {
                    out.push(-1);
                    continue;
                }
                Some(e) => {
                    out.push(e.0);
                    e.1 += 1;
                    e.2 = t;
                }
            }
        } else {
            let v: i64 = w[2].parse().unwrap();
            if let Some(e) = cache.get_mut(&k) {
                e.0 = v;
                e.1 += 1;
                e.2 = t;
            } else {
                if cache.len() as i64 >= capacity {
                    loop {
                        let Reverse((c, l, old)) = heap.pop().unwrap();
                        if let Some(&(_, oc, ol)) = cache.get(&old) {
                            if oc == c && ol == l {
                                cache.remove(&old);
                                break;
                            }
                        }
                    }
                }
                cache.insert(k, (v, 1, t));
            }
        }
        let e = cache[&k];
        heap.push(Reverse((e.1, e.2, k)));
    }
    let mut keys: Vec<(i64, usize, i64)> = cache.iter().map(|(&k, &(_, c, l))| (c, l, k)).collect();
    keys.sort();
    (out, keys.into_iter().map(|x| x.2).collect())
}

fn lfu_gets(capacity: i64, ops: &[String]) -> Vec<i64> {
    run(capacity, ops).0
}

fn lfu_order(capacity: i64, ops: &[String]) -> Vec<i64> {
    run(capacity, ops).1
}
