// Swift's Set is a hash table, like Rust's HashSet in sets.rs.
func main() {
    var seed = 9
    var total = 0
    var hits = 0
    var commonSum = 0
    for _ in 0..<3 {
        var a = Set<Int>()
        var b = Set<Int>()
        for _ in 0..<40000 {
            seed = (seed * 1103515245 + 12345) % 2147483648
            a.insert((seed / 16) % 100000)
            seed = (seed * 1103515245 + 12345) % 2147483648
            b.insert((seed / 16) % 100000)
        }
        let u = a.union(b)
        let x = a.intersection(b)
        let d = a.subtracting(b)
        total += u.count + 3 * x.count + 7 * d.count
        for v in x {
            commonSum += v
        }
        for v in 0..<100000 {
            if a.contains(v) && !b.contains(v) {
                hits += 1
            }
        }
    }
    print(total, hits, commonSum)
}

main()
