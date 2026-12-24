package main

func min_coins(coins []int, amount int) *int {
	inf := amount + 1
	best := make([]int, amount+1)
	for a := 1; a <= amount; a++ {
		best[a] = inf
		for _, c := range coins {
			if c <= a && best[a-c]+1 < best[a] {
				best[a] = best[a-c] + 1
			}
		}
	}
	if best[amount] >= inf {
		return nil
	}
	r := best[amount]
	return &r
}
