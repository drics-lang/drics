package main

func knapsack(weights []int, values []int, capacity int) int {
	best := make([]int, capacity+1)
	for i, w := range weights {
		for c := capacity; c >= w; c-- {
			if best[c-w]+values[i] > best[c] {
				best[c] = best[c-w] + values[i]
			}
		}
	}
	return best[capacity]
}
