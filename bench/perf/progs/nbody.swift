struct Body {
    var x: Double
    var y: Double
    var z: Double
    var vx: Double
    var vy: Double
    var vz: Double
    var mass: Double
}

func bodies() -> [Body] {
    let pi = 3.141592653589793
    let sm = 4.0 * pi * pi
    let dp = 365.24
    return [
        Body(x: 0.0, y: 0.0, z: 0.0, vx: 0.0, vy: 0.0, vz: 0.0, mass: sm),
        Body(x: 4.84143144246472090, y: -1.16032004402742839, z: -0.103622044471123109,
             vx: 0.00166007664274403694 * dp, vy: 0.00769901118419740425 * dp,
             vz: -0.0000690460016972063023 * dp, mass: 0.000954791938424326609 * sm),
        Body(x: 8.34336671824457987, y: 4.12479856412430479, z: -0.403523417114321381,
             vx: -0.00276742510726862411 * dp, vy: 0.00499852801234917238 * dp,
             vz: 0.0000230417297573763929 * dp, mass: 0.000285885980666130812 * sm),
        Body(x: 12.8943695621391310, y: -15.1111514016986312, z: -0.223307578892655734,
             vx: 0.00296460137564761618 * dp, vy: 0.00237847173959480950 * dp,
             vz: -0.0000296589568540237556 * dp, mass: 0.0000436624404335156298 * sm),
        Body(x: 15.3796971148509165, y: -25.9193146099879641, z: 0.179258772950371181,
             vx: 0.00268067772490389322 * dp, vy: 0.00162824170038242295 * dp,
             vz: -0.0000951592254519715870 * dp, mass: 0.0000515138902046611451 * sm),
    ]
}

func offsetMomentum(_ bs: inout [Body]) {
    var px = 0.0, py = 0.0, pz = 0.0
    for b in bs {
        px += b.vx * b.mass
        py += b.vy * b.mass
        pz += b.vz * b.mass
    }
    let sm = bs[0].mass
    bs[0].vx = 0.0 - px / sm
    bs[0].vy = 0.0 - py / sm
    bs[0].vz = 0.0 - pz / sm
}

func energy(_ bs: [Body]) -> Double {
    var e = 0.0
    let n = bs.count
    for i in 0..<n {
        let b = bs[i]
        e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz)
        for j in (i + 1)..<n {
            let c = bs[j]
            let dx = b.x - c.x
            let dy = b.y - c.y
            let dz = b.z - c.z
            e -= b.mass * c.mass / (dx * dx + dy * dy + dz * dz).squareRoot()
        }
    }
    return e
}

func advance(_ bs: inout [Body], _ dt: Double) {
    let n = bs.count
    for i in 0..<n {
        var b = bs[i]
        for j in (i + 1)..<n {
            var c = bs[j]
            let dx = b.x - c.x
            let dy = b.y - c.y
            let dz = b.z - c.z
            let d2 = dx * dx + dy * dy + dz * dz
            let mag = dt / (d2 * d2.squareRoot())
            b.vx -= dx * c.mass * mag
            b.vy -= dy * c.mass * mag
            b.vz -= dz * c.mass * mag
            c.vx += dx * b.mass * mag
            c.vy += dy * b.mass * mag
            c.vz += dz * b.mass * mag
            bs[j] = c
        }
        b.x += dt * b.vx
        b.y += dt * b.vy
        b.z += dt * b.vz
        bs[i] = b
    }
}

func main() {
    var bs = bodies()
    offsetMomentum(&bs)
    let e0 = energy(bs)
    for _ in 0..<25_000 {
        advance(&bs, 0.01)
    }
    let e1 = energy(bs)
    print(Int(e0 * 1000000000.0), Int(e1 * 1000000000.0))
}

main()
