package main

import (
	"fmt"
	"slices"
)

func main() {
	var total int64
	seed := int64(42)
	for range 4 {
		var xs []int64
		for i := 0; i < 200_000; i++ {
			seed = (seed*1103515245 + 12345) % 2147483648
			xs = append(xs, seed%1_000_000)
		}
		ys := slices.Clone(xs)
		slices.Sort(ys)
		total += ys[0] + ys[100_000] + ys[199_999]
	}
	fmt.Println(total)
}
