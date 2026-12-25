// Like `std::hint::black_box` in edit_distance.rs: an opaque value, so the optimizer cannot
// fold the work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func generate(_ n: Int, _ seed0: Int) -> String {
    let letters = ["a", "c", "g", "t"]
    var parts: [String] = []
    var seed = seed0
    for _ in 0..<n {
        seed = (seed * 1103515245 + 12345) % 2147483648
        parts.append(letters[(seed / 65536) % 4])
    }
    return parts.joined()
}

func main() {
    let a = Array(generate(blackBox(900), 1).utf8)
    let b = Array(generate(blackBox(850), 2).utf8)
    let n = a.count
    let m = b.count
    var table: [[Int]] = [Array(0...m)]
    for i in 1...n {
        let prev = table[i - 1]
        var row: [Int] = [i]
        for j in 1...m {
            let cost = a[i - 1] == b[j - 1] ? 0 : 1
            row.append(min(min(prev[j] + 1, row[j - 1] + 1), prev[j - 1] + cost))
        }
        table.append(row)
    }
    var checksum = 0
    for i in 0...n {
        checksum = (checksum * 31 + table[i][m]) % 1000000007
    }
    print(table[n][m], checksum)
}

main()
