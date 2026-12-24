package main

import (
	"errors"
	"strings"
)

func shell_words(line string) ([]string, error) {
	words := []string{}
	var cur strings.Builder
	inWord := false
	n := len(line)
	for i := 0; i < n; {
		c := line[i]
		switch c {
		case ' ', '\t':
			if inWord {
				words = append(words, cur.String())
				cur.Reset()
				inWord = false
			}
			i++
		case '\\':
			if i+1 >= n {
				return nil, errors.New("trailing backslash")
			}
			cur.WriteByte(line[i+1])
			inWord = true
			i += 2
		case '\'':
			j := strings.IndexByte(line[i+1:], '\'')
			if j < 0 {
				return nil, errors.New("unterminated single quote")
			}
			cur.WriteString(line[i+1 : i+1+j])
			inWord = true
			i += j + 2
		case '"':
			i++
			for {
				if i >= n {
					return nil, errors.New("unterminated double quote")
				}
				d := line[i]
				if d == '"' {
					i++
					break
				}
				if d == '\\' && i+1 < n {
					e := line[i+1]
					if e != '"' && e != '\\' {
						cur.WriteByte(d)
					}
					cur.WriteByte(e)
					i += 2
				} else {
					cur.WriteByte(d)
					i++
				}
			}
			inWord = true
		default:
			cur.WriteByte(c)
			inWord = true
			i++
		}
	}
	if inWord {
		words = append(words, cur.String())
	}
	return words, nil
}
