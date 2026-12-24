package main

import "fmt"

func mapSlice[T, U any](xs []T, f func(T) U) []U {
	out := make([]U, 0, len(xs))
	for _, x := range xs {
		out = append(out, f(x))
	}
	return out
}

func filter[T any](xs []T, keep func(T) bool) []T {
	var out []T
	for _, x := range xs {
		if keep(x) {
			out = append(out, x)
		}
	}
	return out
}

func fold[T, A any](xs []T, init A, f func(A, T) A) A {
	acc := init
	for _, x := range xs {
		acc = f(acc, x)
	}
	return acc
}

func main() {
	xs := make([]int64, 200_000)
	for i := range xs {
		xs[i] = int64(i)
	}
	var total int64
	for r := int64(0); r < 5; r++ {
		k := r + 3
		ys := mapSlice(xs, func(x int64) int64 { return x*k + 1 })
		zs := filter(ys, func(y int64) bool { return y%3 != 0 })
		total += fold(zs, int64(0), func(acc, z int64) int64 { return (acc + z) % 1_000_000_007 })
	}
	fmt.Println(total)
}
