// `unicodeScalars.count` is the exact counterpart of Rust's `chars().count()` and Go's
// `utf8.RuneCountInString`; every string here is ASCII, so it equals `count` (characters).
func main() {
    var total = 0
    for _ in 0..<20 {
        var parts: [String] = []
        for i in 0..<20_000 {
            parts.append("w\(i % 97)x")
        }
        let text = parts.joined(separator: ",")
        let words = text.split(separator: ",", omittingEmptySubsequences: false)
        for w in words {
            total += w.unicodeScalars.count
        }
        total += text.unicodeScalars.count
    }
    print(total)
}

main()
