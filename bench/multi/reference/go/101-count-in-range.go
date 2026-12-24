package main

import "sort"

func count_in_range(xs []int, lo int, hi int) int {
	if lo > hi {
		return 0
	}
	upper := sort.Search(len(xs), func(i int) bool { return xs[i] > hi })
	lower := sort.Search(len(xs), func(i int) bool { return xs[i] >= lo })
	return upper - lower
}
