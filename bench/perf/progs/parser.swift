enum ParseError: Error {
    case empty
    case badDigit(String)
}

func parseField(_ s: Substring) throws(ParseError) -> Int {
    var n = 0
    if s.isEmpty {
        throw .empty
    }
    for c in s.unicodeScalars {
        if c < "0" || c > "9" {
            throw .badDigit("bad digit \(c)")
        }
        n = n * 10 + (Int(c.value) - 48)
    }
    return n
}

func parseLine(_ line: String) throws(ParseError) -> Int {
    var total = 0
    for f in line.split(separator: " ", omittingEmptySubsequences: false) {
        total += try parseField(f)
    }
    return total
}

func main() {
    var lines: [String] = []
    for i in 0..<1000 {
        if i % 10 == 0 {
            lines.append("\(i) 12 x\(i)")
        } else {
            lines.append("\(i) 345 6789 \(i * 7)")
        }
    }
    var good = 0
    var bad = 0
    var total = 0
    for _ in 0..<100 {
        for line in lines {
            do {
                total += try parseLine(line)
                good += 1
            } catch {
                bad += 1
            }
        }
    }
    print(good, bad, total)
}

main()
