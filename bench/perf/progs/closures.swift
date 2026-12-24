func main() {
    let xs = Array(0..<200_000)
    var total = 0
    for r in 0..<5 {
        let k = r + 3
        let ys = xs.map { $0 * k + 1 }
        let zs = ys.filter { $0 % 3 != 0 }
        total += zs.reduce(0) { ($0 + $1) % 1_000_000_007 }
    }
    print(total)
}

main()
