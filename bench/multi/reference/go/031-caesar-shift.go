package main

import "strings"

func caesar_shift(text string, shift int) string {
	s := rune(((shift % 26) + 26) % 26)
	var b strings.Builder
	for _, c := range text {
		switch {
		case c >= 'a' && c <= 'z':
			c = 'a' + (c-'a'+s)%26
		case c >= 'A' && c <= 'Z':
			c = 'A' + (c-'A'+s)%26
		}
		b.WriteRune(c)
	}
	return b.String()
}
