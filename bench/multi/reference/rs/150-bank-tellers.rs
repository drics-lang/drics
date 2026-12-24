use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, PartialEq)]
struct Customer {
    arrive: i64,
    service: i64,
    vip: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Visit {
    start: i64,
    teller: i64,
}

fn run(tellers: i64, patience: i64, customers: &[Customer]) -> (Vec<Visit>, Vec<i64>) {
    assert!(tellers >= 1 && patience >= 0);
    for c in customers {
        assert!(c.arrive >= 0 && c.service >= 1);
    }
    let n = customers.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| (customers[i].arrive, i));
    let mut free: BinaryHeap<Reverse<i64>> = (0..tellers).map(Reverse).collect();
    let mut busy: BinaryHeap<Reverse<(i64, i64)>> = BinaryHeap::new();
    let mut vips: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    let mut regs: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    let mut out = vec![Visit { start: 0, teller: 0 }; n];
    let mut used = vec![0i64; tellers as usize];
    let mut k = 0;
    while k < n || !vips.is_empty() || !regs.is_empty() {
        let mut t = if k < n { Some(customers[order[k]].arrive) } else { None };
        let waiting = !vips.is_empty() || !regs.is_empty();
        if waiting {
            if let Some(&Reverse((f, _))) = busy.peek() {
                if t.map_or(true, |a| f < a) {
                    t = Some(f);
                }
            }
        }
        let t = t.unwrap();
        while let Some(&Reverse((f, tel))) = busy.peek() {
            if f > t {
                break;
            }
            busy.pop();
            free.push(Reverse(tel));
        }
        while k < n && customers[order[k]].arrive == t {
            let i = order[k];
            let item = Reverse((customers[i].arrive, i));
            if customers[i].vip { vips.push(item) } else { regs.push(item) }
            k += 1;
        }
        while !free.is_empty() && (!vips.is_empty() || !regs.is_empty()) {
            let reg_prio = regs.peek().map_or(false, |&Reverse((a, _))| t - a >= patience);
            let take_reg = match (vips.peek(), regs.peek()) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(&Reverse(v)), Some(&Reverse(r))) => reg_prio && r < v,
            };
            let Reverse((_, i)) = if take_reg { regs.pop().unwrap() } else { vips.pop().unwrap() };
            let Reverse(tel) = free.pop().unwrap();
            out[i] = Visit { start: t, teller: tel };
            used[tel as usize] += customers[i].service;
            busy.push(Reverse((t + customers[i].service, tel)));
        }
    }
    (out, used)
}

fn serve_bank(tellers: i64, patience: i64, customers: &[Customer]) -> Vec<Visit> {
    run(tellers, patience, customers).0
}

fn teller_busy(tellers: i64, patience: i64, customers: &[Customer]) -> Vec<i64> {
    run(tellers, patience, customers).1
}
