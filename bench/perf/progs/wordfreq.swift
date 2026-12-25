func main() {
    let syl = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"]
    var words: [String] = []
    var seed = 11
    for _ in 0..<200_000 {
        seed = (seed * 1103515245 + 12345) % 2147483648
        let r = seed / 65536
        let c = (r / 64) % 10
        var w = syl[r % 8] + syl[(r / 8) % 8]
        if c < 8 {
            w = w + syl[c]
        }
        words.append(w)
    }
    let text = words.joined(separator: " ")
    var counts: [String: Int] = [:]
    for w in text.split(whereSeparator: { $0 == " " || $0 == "\n" || $0 == "\t" }) {
        counts[String(w), default: 0] += 1
    }
    var checksum = 0
    var best = 0
    for w in counts.keys.sorted() {
        let n = counts[w]!
        checksum = (checksum * 31 + n) % 1000000007
        best = max(best, n)
    }
    print(counts.count, best, checksum)
}

main()
