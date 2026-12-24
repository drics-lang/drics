use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq)]
struct Car {
    at: i64,
    lane: String,
}

const NAMES: [&str; 4] = ["NS green", "NS yellow", "EW green", "EW yellow"];

fn lane_index(l: &str) -> usize {
    match l {
        "N" => 0,
        "S" => 1,
        "E" => 2,
        _ => 3,
    }
}

fn run(green_ns: i64, green_ew: i64, yellow: i64, cars: &[Car], ticks: i64) -> (Vec<i64>, Vec<String>) {
    assert!(green_ns >= 1 && green_ew >= 1 && yellow >= 1 && ticks >= 0);
    for c in cars {
        assert!(c.at >= 0 && ["N", "S", "E", "W"].contains(&c.lane.as_str()));
    }
    let length = [green_ns, yellow, green_ew, yellow];
    let mut arrivals: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, c) in cars.iter().enumerate() {
        arrivals.entry(c.at).or_default().push(i);
    }
    let mut q: Vec<VecDeque<usize>> = vec![VecDeque::new(); 4];
    let mut left = vec![-1i64; cars.len()];
    let mut log = Vec::new();
    let (mut phase, mut remaining) = (0usize, green_ns);
    for t in 0..ticks {
        if let Some(list) = arrivals.get(&t) {
            for &i in list {
                q[lane_index(&cars[i].lane)].push_back(i);
            }
        }
        log.push(NAMES[phase].to_string());
        let mut change;
        if phase == 0 || phase == 2 {
            let (road, other) = if phase == 0 { ([0, 1], [2, 3]) } else { ([2, 3], [0, 1]) };
            for &l in &road {
                if let Some(i) = q[l].pop_front() {
                    left[i] = t;
                }
            }
            remaining -= 1;
            change = remaining == 0;
            if !change && road.iter().all(|&l| q[l].is_empty()) && other.iter().any(|&l| !q[l].is_empty()) {
                change = true;
            }
        } else {
            remaining -= 1;
            change = remaining == 0;
        }
        if change {
            phase = (phase + 1) % 4;
            remaining = length[phase];
        }
    }
    (left, log)
}

fn traffic(green_ns: i64, green_ew: i64, yellow: i64, cars: &[Car], ticks: i64) -> Vec<i64> {
    run(green_ns, green_ew, yellow, cars, ticks).0
}

fn light_log(green_ns: i64, green_ew: i64, yellow: i64, cars: &[Car], ticks: i64) -> Vec<String> {
    run(green_ns, green_ew, yellow, cars, ticks).1
}
