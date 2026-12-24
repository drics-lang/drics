package main

func max_window_sum(xs []int, k int) *int {
	if k < 1 {
		panic("precondition broken: k >= 1")
	}
	if len(xs) < k {
		return nil
	}
	s := 0
	for _, x := range xs[:k] {
		s += x
	}
	best := s
	for i := k; i < len(xs); i++ {
		s += xs[i] - xs[i-k]
		if s > best {
			best = s
		}
	}
	return &best
}
