package main

import "sort"

func group_anagrams(words []string) [][]string {
	index := map[string]int{}
	groups := [][]string{}
	for _, w := range words {
		b := []byte(w)
		sort.Slice(b, func(i, j int) bool { return b[i] < b[j] })
		key := string(b)
		if g, ok := index[key]; ok {
			groups[g] = append(groups[g], w)
		} else {
			index[key] = len(groups)
			groups = append(groups, []string{w})
		}
	}
	sort.SliceStable(groups, func(i, j int) bool { return len(groups[i]) > len(groups[j]) })
	return groups
}
