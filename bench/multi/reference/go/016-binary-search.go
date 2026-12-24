package main

func binary_search(xs []int, target int) *int {
	lo, hi := 0, len(xs)
	for lo < hi {
		mid := lo + (hi-lo)/2
		if xs[mid] == target {
			return &mid
		} else if xs[mid] < target {
			lo = mid + 1
		} else {
			hi = mid
		}
	}
	return nil
}
