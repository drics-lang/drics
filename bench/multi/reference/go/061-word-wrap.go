package main

import "strings"

func word_wrap(text string, width int) []string {
	if width < 1 {
		panic("requires width >= 1")
	}
	pieces := []string{}
	for _, w := range strings.Fields(text) {
		for len(w) > width {
			pieces = append(pieces, w[:width])
			w = w[width:]
		}
		pieces = append(pieces, w)
	}
	lines := []string{}
	cur := ""
	for _, p := range pieces {
		switch {
		case cur == "":
			cur = p
		case len(cur)+1+len(p) <= width:
			cur += " " + p
		default:
			lines = append(lines, cur)
			cur = p
		}
	}
	if cur != "" {
		lines = append(lines, cur)
	}
	return lines
}
