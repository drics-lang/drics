use std::cmp::Reverse;
use std::collections::BinaryHeap;

fn assign_rooms(meetings: &[Vec<i64>]) -> Vec<i64> {
    for m in meetings {
        assert!(m.len() == 2 && 0 <= m[0] && m[0] < m[1]);
    }
    let mut order: Vec<usize> = (0..meetings.len()).collect();
    order.sort_by_key(|&i| (meetings[i][0], i));
    let mut free = BinaryHeap::new();
    let mut busy = BinaryHeap::new();
    let mut rooms = 0;
    let mut out = vec![0; meetings.len()];
    for i in order {
        let (s, e) = (meetings[i][0], meetings[i][1]);
        while let Some(&Reverse((end, r))) = busy.peek() {
            if end > s {
                break;
            }
            busy.pop();
            free.push(Reverse(r));
        }
        let r = match free.pop() {
            Some(Reverse(r)) => r,
            None => {
                rooms += 1;
                rooms - 1
            }
        };
        out[i] = r;
        busy.push(Reverse((e, r)));
    }
    out
}

fn rooms_needed(meetings: &[Vec<i64>]) -> i64 {
    assign_rooms(meetings).iter().map(|&r| r + 1).max().unwrap_or(0)
}
