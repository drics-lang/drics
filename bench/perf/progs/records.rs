#[derive(Clone, Copy)]
struct Point {
    x: i64,
    y: i64,
}

fn step(p: Point, i: i64) -> Point {
    Point { x: p.y, y: (p.x + p.y + i) % 1_000_003 }
}

fn main() {
    let mut p = Point { x: 1, y: 2 };
    let mut total: i64 = 0;
    let mut i: i64 = 0;
    let n = std::hint::black_box(1_500_000);
    while i < n {
        p = step(p, i);
        total += p.x;
        i += 1;
    }
    println!("{} {} {}", total, p.x, p.y);
}
