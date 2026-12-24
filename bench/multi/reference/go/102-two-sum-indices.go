package main

type Pair struct {
	left  int
	right int
}

func two_sum(xs []int, target int) *Pair {
	first := map[int]int{}
	for j, x := range xs {
		if i, ok := first[target-x]; ok {
			return &Pair{left: i, right: j}
		}
		if _, ok := first[x]; !ok {
			first[x] = j
		}
	}
	return nil
}
