use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
struct Call {
    at: i64,
    floor: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Stop {
    tick: i64,
    floor: i64,
}

fn elevator_stops(start: i64, calls: &[Call]) -> Vec<Stop> {
    let last = calls.iter().map(|c| c.at).max().unwrap_or(-1);
    let mut pending: BTreeSet<i64> = BTreeSet::new();
    let (mut floor, mut dir) = (start, 0i64);
    let mut stops = Vec::new();
    let mut t = 0;
    while t <= last || !pending.is_empty() {
        for c in calls.iter().filter(|c| c.at == t) {
            pending.insert(c.floor);
        }
        if pending.remove(&floor) {
            stops.push(Stop { tick: t, floor });
        } else if pending.is_empty() {
            dir = 0;
        } else {
            let above = pending.range(floor + 1..).next().copied();
            let below = pending.range(..floor).next_back().copied();
            let keep = (dir == 1 && above.is_some()) || (dir == -1 && below.is_some());
            if !keep {
                dir = match (above, below) {
                    (Some(a), Some(b)) => {
                        if a - floor <= floor - b {
                            1
                        } else {
                            -1
                        }
                    }
                    (Some(_), None) => 1,
                    _ => -1,
                };
            }
            floor += dir;
        }
        t += 1;
    }
    stops
}
