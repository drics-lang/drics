func main() {
    var total = 0
    var seed = 42
    for _ in 0..<4 {
        var xs: [Int] = []
        for _ in 0..<200_000 {
            seed = (seed * 1103515245 + 12345) % 2147483648
            xs.append(seed % 1_000_000)
        }
        var ys = xs
        ys.sort()
        total += ys[0] + ys[100_000] + ys[199_999]
    }
    print(total)
}

main()
