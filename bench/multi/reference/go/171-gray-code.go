package main

func gray_code(n int) []int {
	if n < 0 || n > 16 {
		panic("precondition: 0 <= n <= 16")
	}
	out := []int{}
	for i := 0; i < 1<<n; i++ {
		out = append(out, i^(i>>1))
	}
	return out
}
