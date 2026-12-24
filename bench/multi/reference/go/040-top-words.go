package main

import (
	"sort"
	"strings"
)

func top_words(text string, k int) []string {
	if k <= 0 {
		return []string{}
	}
	counts := map[string]int{}
	var cur strings.Builder
	flush := func() {
		if cur.Len() > 0 {
			counts[strings.ToLower(cur.String())]++
			cur.Reset()
		}
	}
	for _, c := range text {
		if (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') {
			cur.WriteRune(c)
		} else {
			flush()
		}
	}
	flush()
	ws := []string{}
	for w := range counts {
		ws = append(ws, w)
	}
	sort.Slice(ws, func(i, j int) bool {
		if counts[ws[i]] != counts[ws[j]] {
			return counts[ws[i]] > counts[ws[j]]
		}
		return ws[i] < ws[j]
	})
	if len(ws) > k {
		ws = ws[:k]
	}
	return ws
}
