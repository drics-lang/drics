package main

func sum_evens(xs []int) int {
	s := 0
	for _, x := range xs {
		if x%2 == 0 {
			s += x
		}
	}
	return s
}
