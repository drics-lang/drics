package main

import (
	"strconv"
	"strings"
)

func run_length(text string) string {
	cs := []rune(text)
	var b strings.Builder
	i := 0
	for i < len(cs) {
		j := i
		for j < len(cs) && cs[j] == cs[i] {
			j++
		}
		b.WriteRune(cs[i])
		b.WriteString(strconv.Itoa(j - i))
		i = j
	}
	return b.String()
}
