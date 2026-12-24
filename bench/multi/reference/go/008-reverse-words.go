package main

import "strings"

func reverse_words(text string) string {
	ws := []string{}
	for _, w := range strings.Split(text, " ") {
		if w != "" {
			ws = append(ws, w)
		}
	}
	for i, j := 0, len(ws)-1; i < j; i, j = i+1, j-1 {
		ws[i], ws[j] = ws[j], ws[i]
	}
	return strings.Join(ws, " ")
}
