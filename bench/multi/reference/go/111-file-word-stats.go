package main

import (
	"errors"
	"os"
	"strings"
	"unicode/utf8"
)

type TextStats struct {
	lines int
	words int
	chars int
}

func file_stats(path string) (TextStats, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return TextStats{}, errors.New("cannot read " + path)
	}
	text := string(data)
	lines := strings.Count(text, "\n")
	if text != "" && !strings.HasSuffix(text, "\n") {
		lines++
	}
	words := len(strings.FieldsFunc(text, func(r rune) bool {
		return r == ' ' || r == '\t' || r == '\n' || r == '\r'
	}))
	return TextStats{lines: lines, words: words, chars: utf8.RuneCountInString(text)}, nil
}
