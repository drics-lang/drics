package main

import (
	"errors"
	"os"
	"strings"
)

func count_matching(path string, word string) (int, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return 0, errors.New("cannot read " + path)
	}
	text := string(data)
	if text == "" {
		return 0, nil
	}
	lines := strings.Split(text, "\n")
	if strings.HasSuffix(text, "\n") {
		lines = lines[:len(lines)-1]
	}
	n := 0
	for _, l := range lines {
		if strings.Contains(l, word) {
			n++
		}
	}
	return n, nil
}
