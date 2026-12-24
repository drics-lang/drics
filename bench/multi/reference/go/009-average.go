package main

func average(xs []int) *float64 {
	if len(xs) == 0 {
		return nil
	}
	s := 0
	for _, x := range xs {
		s += x
	}
	m := float64(s) / float64(len(xs))
	return &m
}
