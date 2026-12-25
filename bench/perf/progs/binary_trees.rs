enum Tree {
    Leaf,
    Node(Box<Tree>, Box<Tree>),
}

fn make(depth: i64) -> Tree {
    if depth == 0 {
        Tree::Node(Box::new(Tree::Leaf), Box::new(Tree::Leaf))
    } else {
        Tree::Node(Box::new(make(depth - 1)), Box::new(make(depth - 1)))
    }
}

fn check(t: &Tree) -> i64 {
    match t {
        Tree::Leaf => 0,
        Tree::Node(l, r) => 1 + check(l) + check(r),
    }
}

fn main() {
    let max_depth: i64 = std::hint::black_box(13);
    let stretch = check(&make(max_depth + 1));
    let long_lived = make(max_depth);
    let mut total: i64 = 0;
    let mut depth = 4;
    let mut iterations: i64 = 2i64.pow(max_depth as u32);
    while depth <= max_depth {
        for _ in 0..iterations {
            total += check(&make(depth));
        }
        iterations /= 4;
        depth += 2;
    }
    println!("{} {} {}", stretch, total, check(&long_lived));
}
