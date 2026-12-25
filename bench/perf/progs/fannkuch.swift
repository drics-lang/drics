// Like `std::hint::black_box` in fannkuch.rs: an opaque value, so the optimizer cannot fold
// the work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func fannkuch(_ n: Int) -> (Int, Int) {
    var perm1 = Array(0..<n)
    var count = [Int](repeating: 0, count: n)
    var maxFlips = 0
    var checksum = 0
    var permCount = 0
    var r = n
    while true {
        while r != 1 {
            count[r - 1] = r
            r -= 1
        }
        var perm = perm1
        var flips = 0
        var k = perm[0]
        while k != 0 {
            var i = 0
            var j = k
            while i < j {
                perm.swapAt(i, j)
                i += 1
                j -= 1
            }
            flips += 1
            k = perm[0]
        }
        maxFlips = max(maxFlips, flips)
        if permCount % 2 == 0 {
            checksum += flips
        } else {
            checksum -= flips
        }
        while true {
            if r == n {
                return (checksum, maxFlips)
            }
            let perm0 = perm1[0]
            for i in 0..<r {
                perm1[i] = perm1[i + 1]
            }
            perm1[r] = perm0
            count[r] -= 1
            if count[r] > 0 {
                break
            }
            r += 1
        }
        permCount += 1
    }
}

func main() {
    var checksum = 0
    var maxFlips = 0
    for _ in 0..<3 {
        let (c, m) = fannkuch(blackBox(8))
        checksum += c
        maxFlips += m
    }
    print(checksum, maxFlips)
}

main()
