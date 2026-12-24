// Swift's Dictionary is a hash table, like Rust's HashMap in map.rs and Go's map. The Swift
// standard library has no ordered map, so there is no Swift counterpart of map_btree.rs (Drics's
// Map is an ordered B-tree).
func main() {
    var m: [Int: Int] = [:]
    var seed = 7
    for i in 0..<200_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648
        m[seed % 1_000_000] = i
    }
    var hits = 0
    var total = 0
    seed = 7
    for i in 0..<200_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648
        let k = (seed + i % 2) % 1_000_000
        if let v = m[k] {
            hits += 1
            total += v
        }
    }
    print(m.count, hits, total)
}

main()
