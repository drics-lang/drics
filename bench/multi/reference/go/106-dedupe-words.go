package main

import "strings"

func dedupe_words(words []string) []string {
	seen := map[string]bool{}
	out := []string{}
	for _, w := range words {
		k := strings.ToLower(w)
		if !seen[k] {
			seen[k] = true
			out = append(out, w)
		}
	}
	return out
}
