package main

import "strings"

var smallWords = map[string]bool{"a": true, "an": true, "and": true, "as": true, "at": true, "but": true,
	"by": true, "for": true, "in": true, "nor": true, "of": true, "on": true, "or": true, "the": true, "to": true}

func asciiLower(s string) string {
	b := []byte(s)
	for i, c := range b {
		if c >= 'A' && c <= 'Z' {
			b[i] = c + 32
		}
	}
	return string(b)
}

func title_case(text string) string {
	parts := strings.Split(text, " ")
	first, last := -1, -1
	for i, p := range parts {
		if p != "" {
			if first < 0 {
				first = i
			}
			last = i
		}
	}
	for i, p := range parts {
		if p == "" {
			continue
		}
		w := asciiLower(p)
		edge := i == first || i == last
		if (edge || !smallWords[w]) && w[0] >= 'a' && w[0] <= 'z' {
			w = string(w[0]-32) + w[1:]
		}
		parts[i] = w
	}
	return strings.Join(parts, " ")
}
