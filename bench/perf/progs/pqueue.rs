use std::cmp::Reverse;
use std::collections::BinaryHeap;

fn main() {
    let mut heap: BinaryHeap<Reverse<(i64, i64)>> = BinaryHeap::new();
    let mut seed: i64 = 3;
    let mut next_id: i64 = 0;
    while next_id < 1000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        heap.push(Reverse(((seed / 65536) % 1000, next_id)));
        next_id += 1;
    }
    let mut checksum: i64 = 0;
    let mut last: i64 = 0;
    let steps = std::hint::black_box(150_000);
    for _ in 0..steps {
        let Reverse((t, id)) = heap.pop().unwrap_or(Reverse((0, 0)));
        checksum = (checksum + t * (id % 7 + 1)) % 1000000007;
        last = t;
        seed = (seed * 1103515245 + 12345) % 2147483648;
        heap.push(Reverse((t + 1 + (seed / 65536) % 1000, next_id)));
        next_id += 1;
    }
    println!("{} {} {}", checksum, last, heap.len());
}
