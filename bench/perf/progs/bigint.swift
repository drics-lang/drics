// Swift's standard library has no big integer: a minimal one, as Drics's own (src/bigint.rs)
// and bigint.rs here: base-2^32 limbs, least significant first, and decimal text by repeated
// division by 10^9.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func mulSmall(_ m: inout [UInt32], _ k: UInt32) {
    var carry: UInt64 = 0
    for i in 0..<m.count {
        let t = UInt64(m[i]) * UInt64(k) + carry
        m[i] = UInt32(truncatingIfNeeded: t)
        carry = t >> 32
    }
    if carry > 0 {
        m.append(UInt32(carry))
    }
}

func divSmall(_ m: inout [UInt32], _ d: UInt32) -> UInt32 {
    var r: UInt64 = 0
    var i = m.count - 1
    while i >= 0 {
        let cur = (r << 32) | UInt64(m[i])
        m[i] = UInt32(cur / UInt64(d))
        r = cur % UInt64(d)
        i -= 1
    }
    while let last = m.last, last == 0 {
        m.removeLast()
    }
    return UInt32(r)
}

func toDecimal(_ mag: [UInt32]) -> String {
    var m = mag
    var parts: [UInt32] = []
    while !m.isEmpty {
        parts.append(divSmall(&m, 1_000_000_000))
    }
    var s = String(parts[parts.count - 1])
    var i = parts.count - 2
    while i >= 0 {
        let p = String(parts[i])
        s += String(repeating: "0", count: 9 - p.count) + p
        i -= 1
    }
    return s
}

func main() {
    let n = blackBox(20000)
    var f: [UInt32] = [1]
    for i in 1...n {
        mulSmall(&f, UInt32(i))
    }
    let digits = toDecimal(f)
    var total = 0
    for c in digits.utf8 {
        total += Int(c) - 48
    }
    print(digits.utf8.count, total)
}

main()
