package main

func apply_n(f func(int) int, x int, n int) int {
	if n < 0 {
		panic("precondition broken: n >= 0")
	}
	for i := 0; i < n; i++ {
		x = f(x)
	}
	return x
}
