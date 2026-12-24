// Like `std::hint::black_box` in spectral.rs: an opaque value, so the optimizer cannot fold the
// work.
@_optimize(none)
func blackBox(_ x: Int) -> Int { x }

func a(_ i: Int, _ j: Int) -> Double {
    1.0 / Double((i + j) * (i + j + 1) / 2 + i + 1)
}

func mulAv(_ v: [Double], _ n: Int) -> [Double] {
    var out: [Double] = []
    for i in 0..<n {
        var s = 0.0
        for j in 0..<n {
            s += a(i, j) * v[j]
        }
        out.append(s)
    }
    return out
}

func mulAtv(_ v: [Double], _ n: Int) -> [Double] {
    var out: [Double] = []
    for i in 0..<n {
        var s = 0.0
        for j in 0..<n {
            s += a(j, i) * v[j]
        }
        out.append(s)
    }
    return out
}

func main() {
    let n = blackBox(150)
    var u = [Double](repeating: 1.0, count: n)
    var v: [Double] = []
    for _ in 0..<10 {
        v = mulAtv(mulAv(u, n), n)
        u = mulAtv(mulAv(v, n), n)
    }
    var vbv = 0.0
    var vv = 0.0
    for i in 0..<n {
        vbv += u[i] * v[i]
        vv += v[i] * v[i]
    }
    print(Int(vbv / vv * 1000000000.0))
}

main()
