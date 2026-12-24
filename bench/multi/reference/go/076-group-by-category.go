package main

type Entry struct {
	category string
	amount   int
}

func group_by_category(entries []Entry) map[string][]int {
	out := map[string][]int{}
	for _, e := range entries {
		out[e.category] = append(out[e.category], e.amount)
	}
	return out
}
