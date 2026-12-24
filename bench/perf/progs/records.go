package main

import "fmt"

type Point struct {
	x, y int64
}

func step(p Point, i int64) Point {
	return Point{x: p.y, y: (p.x + p.y + i) % 1_000_003}
}

func main() {
	p := Point{x: 1, y: 2}
	var total int64
	n := int64(1_500_000)
	for i := int64(0); i < n; i++ {
		p = step(p, i)
		total += p.x
	}
	fmt.Println(total, p.x, p.y)
}
