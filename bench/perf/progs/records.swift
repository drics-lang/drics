// Like `std::hint::black_box` in records.rs: an opaque value, so the optimizer cannot fold
// the work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

struct Point {
    var x: Int
    var y: Int
}

func step(_ p: Point, _ i: Int) -> Point {
    Point(x: p.y, y: (p.x + p.y + i) % 1_000_003)
}

func main() {
    var p = Point(x: 1, y: 2)
    var total = 0
    let n = blackBox(1_500_000)
    var i = 0
    while i < n {
        p = step(p, i)
        total += p.x
        i += 1
    }
    print(total, p.x, p.y)
}

main()
