func generate(_ n: Int) -> String {
    var parts: [String] = []
    var seed = 5
    for i in 0..<n {
        seed = (seed * 1103515245 + 12345) % 2147483648
        let r = seed / 65536
        let flag: String
        switch r % 3 {
        case 0: flag = "true"
        case 1: flag = "false"
        default: flag = "null"
        }
        parts.append("{\"id\": \(i), \"v\":\(seed % 100000),\"s\": \"w\(r % 97)\", \"ok\":\(flag), \"t\": [\(r % 10),\(r % 1000)]}")
    }
    return "[" + parts.joined(separator: ", ") + "]"
}

func main() {
    let text = generate(15000)
    let cs = Array(text.utf8)
    let n = cs.count
    var tokens = 0, strings = 0, strLen = 0, numbers = 0, numSum = 0, words = 0
    var i = 0
    while i < n {
        let c = cs[i]
        if c == 32 {
            i += 1
        } else if c == 34 {
            i += 1
            let start = i
            while cs[i] != 34 {
                i += 1
            }
            strLen += i - start
            i += 1
            strings += 1
            tokens += 1
        } else if c >= 48 && c <= 57 {
            var v = 0
            while i < n && cs[i] >= 48 && cs[i] <= 57 {
                v = v * 10 + Int(cs[i] - 48)
                i += 1
            }
            numbers += 1
            numSum = (numSum + v) % 1000000007
            tokens += 1
        } else if c >= 97 && c <= 122 {
            while i < n && cs[i] >= 97 && cs[i] <= 122 {
                i += 1
            }
            words += 1
            tokens += 1
        } else {
            tokens += 1
            i += 1
        }
    }
    print(n, tokens, strings, strLen, numbers, numSum, words)
}

main()
