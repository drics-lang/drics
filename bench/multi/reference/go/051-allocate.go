package main

import "sort"

func allocate(total int, weights []int) []int {
	if total < 0 {
		panic("precondition: total >= 0")
	}
	W := 0
	for _, w := range weights {
		if w < 0 {
			panic("precondition: weights >= 0")
		}
		W += w
	}
	if W <= 0 {
		panic("precondition: sum of weights > 0")
	}
	q, r := total/W, total%W
	parts := make([]int, len(weights))
	rem := make([]int, len(weights))
	sum := 0
	for i, w := range weights {
		parts[i] = q*w + (r*w)/W
		rem[i] = (r * w) % W
		sum += parts[i]
	}
	idx := make([]int, len(weights))
	for i := range idx {
		idx[i] = i
	}
	sort.SliceStable(idx, func(a, b int) bool { return rem[idx[a]] > rem[idx[b]] })
	for k := 0; k < total-sum; k++ {
		parts[idx[k]]++
	}
	check := 0
	for _, p := range parts {
		check += p
	}
	if len(parts) != len(weights) || check != total {
		panic("postcondition: parts add up to total")
	}
	return parts
}
