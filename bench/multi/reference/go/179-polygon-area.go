package main

type Point struct {
	x int
	y int
}

type PolyInfo struct {
	area        float64
	orientation Orientation
}

type Orientation int

const (
	Clockwise Orientation = iota
	CounterClockwise
	Degenerate
)

func polygon_info(points []Point) PolyInfo {
	n := len(points)
	if n < 3 {
		return PolyInfo{0, Degenerate}
	}
	s := 0
	for i := 0; i < n; i++ {
		p, q := points[i], points[(i+1)%n]
		s += p.x*q.y - q.x*p.y
	}
	o := Degenerate
	if s > 0 {
		o = CounterClockwise
	} else if s < 0 {
		o = Clockwise
	}
	if s < 0 {
		s = -s
	}
	return PolyInfo{float64(s) / 2, o}
}
