#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Square(i64),
    Rect(i64, i64),
    Tri(i64, i64),
}

fn area(s: &Shape) -> i64 {
    match s {
        Shape::Square(a) => a * a,
        Shape::Rect(w, h) => w * h,
        Shape::Tri(b, h) => b * h / 2,
    }
}

fn largest_index(shapes: &[Shape]) -> Option<i64> {
    let mut best: Option<(usize, i64)> = None;
    for (i, s) in shapes.iter().enumerate() {
        let a = area(s);
        match best {
            Some((_, ba)) if a <= ba => {}
            _ => best = Some((i, a)),
        }
    }
    best.map(|(i, _)| i as i64)
}
