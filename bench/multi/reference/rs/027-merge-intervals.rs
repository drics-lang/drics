#[derive(Debug, Clone, PartialEq)]
struct Interval {
    lo: i64,
    hi: i64,
}

fn merge_intervals(xs: &[Interval]) -> Vec<Interval> {
    let mut sorted = xs.to_vec();
    sorted.sort_by_key(|iv| iv.lo);
    let mut out: Vec<Interval> = Vec::new();
    for iv in sorted {
        match out.last_mut() {
            Some(last) if iv.lo <= last.hi => last.hi = last.hi.max(iv.hi),
            _ => out.push(iv),
        }
    }
    out
}
