package main

import "strings"

func count_words(text string) int {
	n := 0
	for _, w := range strings.Split(text, " ") {
		if w != "" {
			n++
		}
	}
	return n
}
