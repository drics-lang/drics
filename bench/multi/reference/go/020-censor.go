package main

import (
	"strings"
	"unicode/utf8"
)

func censor(text string, banned []string) string {
	if text == "" {
		return ""
	}
	ws := strings.Split(text, " ")
	for i, w := range ws {
		for _, b := range banned {
			if strings.ToLower(w) == strings.ToLower(b) {
				ws[i] = strings.Repeat("*", utf8.RuneCountInString(w))
				break
			}
		}
	}
	return strings.Join(ws, " ")
}
