package main

func running_apply(xs []int, f func(int, int) int) []int {
	out := []int{}
	for i, x := range xs {
		if i == 0 {
			out = append(out, x)
		} else {
			out = append(out, f(out[i-1], x))
		}
	}
	return out
}
