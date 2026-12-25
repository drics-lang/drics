#[derive(Debug, Clone, PartialEq)]
struct Point {
    x: i64,
    y: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct PolyInfo {
    area: f64,
    orientation: Orientation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    Clockwise,
    CounterClockwise,
    Degenerate,
}

fn polygon_info(points: &[Point]) -> PolyInfo {
    let n = points.len();
    if n < 3 {
        return PolyInfo { area: 0.0, orientation: Orientation::Degenerate };
    }
    let mut s = 0i64;
    for i in 0..n {
        let (p, q) = (&points[i], &points[(i + 1) % n]);
        s += p.x * q.y - q.x * p.y;
    }
    let orientation = if s > 0 {
        Orientation::CounterClockwise
    } else if s < 0 {
        Orientation::Clockwise
    } else {
        Orientation::Degenerate
    };
    PolyInfo { area: s.abs() as f64 / 2.0, orientation }
}
