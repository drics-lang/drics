// Like `std::hint::black_box` in mandelbrot.rs: an opaque value, so the optimizer cannot fold
// the work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func main() {
    let size = blackBox(200)
    let maxIter = 50
    var inside = 0
    var total = 0
    for y in 0..<size {
        let ci = 2.0 * Double(y) / Double(size) - 1.0
        for x in 0..<size {
            let cr = 2.0 * Double(x) / Double(size) - 1.5
            var zr = 0.0
            var zi = 0.0
            var i = 0
            while i < maxIter && zr * zr + zi * zi <= 4.0 {
                let t = zr * zr - zi * zi + cr
                zi = 2.0 * zr * zi + ci
                zr = t
                i += 1
            }
            if i == maxIter {
                inside += 1
            }
            total += i
        }
    }
    print(inside, total)
}

main()
