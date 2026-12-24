package main

func partition_by(xs []int, pred func(int) bool) [][]int {
	yes, no := []int{}, []int{}
	for _, x := range xs {
		if pred(x) {
			yes = append(yes, x)
		} else {
			no = append(no, x)
		}
	}
	return [][]int{yes, no}
}
