// Like `std::hint::black_box` in loop_sum.rs: an opaque value, so the optimizer cannot fold
// the work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func main() {
    let n = blackBox(3_000_000)
    var total = 0
    var i = 0
    while i < n {
        total += (i % 7) * i
        i += 1
    }
    print(total)
}

main()
