use std::collections::{HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq)]
struct Report {
    sold: i64,
    lost: i64,
    spoiled: i64,
    orders: i64,
    stock: i64,
}

fn run(start: i64, reorder_at: i64, up_to: i64, lead: i64, shelf: i64, demand: &[i64]) -> (Report, Vec<i64>) {
    assert!(start >= 0 && 0 <= reorder_at && reorder_at < up_to && lead >= 1 && shelf >= 1);
    assert!(demand.iter().all(|&d| d >= 0));
    let mut batches: VecDeque<(i64, i64)> = VecDeque::new();
    if start > 0 {
        batches.push_back((0, start));
    }
    let mut due: HashMap<i64, i64> = HashMap::new();
    let (mut on_order, mut stock) = (0i64, start);
    let mut r = Report { sold: 0, lost: 0, spoiled: 0, orders: 0, stock: 0 };
    let mut levels = Vec::new();
    for (d, &want) in demand.iter().enumerate() {
        let d = d as i64;
        while let Some(&(day, q)) = batches.front() {
            if day > d - shelf {
                break;
            }
            r.spoiled += q;
            stock -= q;
            batches.pop_front();
        }
        if let Some(q) = due.remove(&d) {
            batches.push_back((d, q));
            stock += q;
            on_order -= q;
        }
        let mut take = want.min(stock);
        r.sold += take;
        r.lost += want - take;
        stock -= take;
        while take > 0 {
            let front = batches.front_mut().unwrap();
            if front.1 <= take {
                take -= front.1;
                batches.pop_front();
            } else {
                front.1 -= take;
                take = 0;
            }
        }
        if stock + on_order <= reorder_at {
            let q = up_to - stock - on_order;
            *due.entry(d + lead).or_insert(0) += q;
            on_order += q;
            r.orders += 1;
        }
        levels.push(stock);
    }
    r.stock = stock;
    (r, levels)
}

fn run_stock(start: i64, reorder_at: i64, up_to: i64, lead: i64, shelf: i64, demand: &[i64]) -> Report {
    run(start, reorder_at, up_to, lead, shelf, demand).0
}

fn stock_by_day(start: i64, reorder_at: i64, up_to: i64, lead: i64, shelf: i64, demand: &[i64]) -> Vec<i64> {
    run(start, reorder_at, up_to, lead, shelf, demand).1
}
