package main

import (
	"errors"
	"strings"
)

func normalize_phone(text string) (string, error) {
	var d strings.Builder
	for i, c := range []rune(text) {
		switch {
		case c >= '0' && c <= '9':
			d.WriteRune(c)
		case strings.ContainsRune(" -.()", c):
		case c == '+' && i == 0:
		default:
			return "", errors.New("bad character")
		}
	}
	ds := d.String()
	n := len(ds)
	if strings.HasPrefix(text, "+") {
		if n >= 8 && n <= 15 {
			return "+" + ds, nil
		}
	} else if n == 10 {
		return "+1" + ds, nil
	} else if n == 11 && ds[0] == '1' {
		return "+" + ds, nil
	}
	return "", errors.New("bad length")
}
