package main

func histogram(values []int, width int) map[int]int {
	if width <= 0 {
		panic("width must be > 0")
	}
	out := map[int]int{}
	for _, v := range values {
		q := v / width
		if v%width != 0 && v < 0 {
			q--
		}
		out[q*width]++
	}
	return out
}
