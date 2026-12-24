package main

func edit_distance(a string, b string) int {
	xs, ys := []rune(a), []rune(b)
	prev := make([]int, len(ys)+1)
	for j := range prev {
		prev[j] = j
	}
	for i, x := range xs {
		cur := make([]int, len(ys)+1)
		cur[0] = i + 1
		for j, y := range ys {
			best := prev[j]
			if x != y {
				best++
			}
			if prev[j+1]+1 < best {
				best = prev[j+1] + 1
			}
			if cur[j]+1 < best {
				best = cur[j] + 1
			}
			cur[j+1] = best
		}
		prev = cur
	}
	return prev[len(ys)]
}
