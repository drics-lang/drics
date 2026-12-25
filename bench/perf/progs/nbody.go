package main

import (
	"fmt"
	"math"
)

type Body struct {
	x, y, z, vx, vy, vz, mass float64
}

func bodies() []Body {
	pi := 3.141592653589793
	sm := 4.0 * pi * pi
	dp := 365.24
	return []Body{
		{0.0, 0.0, 0.0, 0.0, 0.0, 0.0, sm},
		{4.84143144246472090, -1.16032004402742839, -0.103622044471123109,
			0.00166007664274403694 * dp, 0.00769901118419740425 * dp,
			-0.0000690460016972063023 * dp, 0.000954791938424326609 * sm},
		{8.34336671824457987, 4.12479856412430479, -0.403523417114321381,
			-0.00276742510726862411 * dp, 0.00499852801234917238 * dp,
			0.0000230417297573763929 * dp, 0.000285885980666130812 * sm},
		{12.8943695621391310, -15.1111514016986312, -0.223307578892655734,
			0.00296460137564761618 * dp, 0.00237847173959480950 * dp,
			-0.0000296589568540237556 * dp, 0.0000436624404335156298 * sm},
		{15.3796971148509165, -25.9193146099879641, 0.179258772950371181,
			0.00268067772490389322 * dp, 0.00162824170038242295 * dp,
			-0.0000951592254519715870 * dp, 0.0000515138902046611451 * sm},
	}
}

func offsetMomentum(bs []Body) {
	var px, py, pz float64
	for _, b := range bs {
		px += b.vx * b.mass
		py += b.vy * b.mass
		pz += b.vz * b.mass
	}
	sm := bs[0].mass
	bs[0].vx = 0.0 - px/sm
	bs[0].vy = 0.0 - py/sm
	bs[0].vz = 0.0 - pz/sm
}

func energy(bs []Body) float64 {
	e := 0.0
	n := len(bs)
	for i := 0; i < n; i++ {
		b := bs[i]
		e += 0.5 * b.mass * (b.vx*b.vx + b.vy*b.vy + b.vz*b.vz)
		for j := i + 1; j < n; j++ {
			c := bs[j]
			dx := b.x - c.x
			dy := b.y - c.y
			dz := b.z - c.z
			e -= b.mass * c.mass / math.Sqrt(dx*dx+dy*dy+dz*dz)
		}
	}
	return e
}

func advance(bs []Body, dt float64) {
	n := len(bs)
	for i := 0; i < n; i++ {
		b := bs[i]
		for j := i + 1; j < n; j++ {
			c := &bs[j]
			dx := b.x - c.x
			dy := b.y - c.y
			dz := b.z - c.z
			d2 := dx*dx + dy*dy + dz*dz
			mag := dt / (d2 * math.Sqrt(d2))
			b.vx -= dx * c.mass * mag
			b.vy -= dy * c.mass * mag
			b.vz -= dz * c.mass * mag
			c.vx += dx * b.mass * mag
			c.vy += dy * b.mass * mag
			c.vz += dz * b.mass * mag
		}
		b.x += dt * b.vx
		b.y += dt * b.vy
		b.z += dt * b.vz
		bs[i] = b
	}
}

func main() {
	bs := bodies()
	offsetMomentum(bs)
	e0 := energy(bs)
	for s := 0; s < 25_000; s++ {
		advance(bs, 0.01)
	}
	e1 := energy(bs)
	fmt.Println(int64(e0*1000000000.0), int64(e1*1000000000.0))
}
