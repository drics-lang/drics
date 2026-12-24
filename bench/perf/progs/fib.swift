// Like Rust's `std::hint::black_box`: an opaque value, so the optimizer cannot fold or hoist
// the work (without it, `swiftc -O` computes fib(27) once, outside the loop).
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func fib(_ n: Int) -> Int {
    if n < 2 {
        return n
    }
    return fib(n - 1) + fib(n - 2)
}

func main() {
    var total = 0
    for _ in 0..<10 {
        total += fib(blackBox(27))
    }
    print(total)
}

main()
