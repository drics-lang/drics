package main

import "strings"

func word_frequency(text string) map[string]int {
	m := map[string]int{}
	for _, w := range strings.Fields(text) {
		m[strings.ToLower(w)]++
	}
	return m
}
