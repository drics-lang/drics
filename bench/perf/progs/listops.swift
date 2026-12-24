func main() {
    var stack: [Int] = []
    var total = 0
    for i in 0..<2_000_000 {
        stack.append(i % 1000)
        if i % 3 == 2 {
            total += stack.popLast() ?? 0
        }
    }
    let snapshot = stack
    for j in 0..<600_000 {
        stack[j] = 0
        total += snapshot[j]
    }
    while let x = stack.popLast() {
        total += x
    }
    print(total, snapshot.count, stack.count)
}

main()
