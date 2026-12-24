package main

import "strings"

func most_common_word(text string) *string {
	counts := map[string]int{}
	order := []string{}
	for _, w := range strings.Split(text, " ") {
		if w == "" {
			continue
		}
		w = strings.ToLower(w)
		if _, ok := counts[w]; !ok {
			order = append(order, w)
		}
		counts[w]++
	}
	if len(order) == 0 {
		return nil
	}
	best := order[0]
	for _, w := range order {
		if counts[w] > counts[best] {
			best = w
		}
	}
	return &best
}
