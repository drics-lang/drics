package main

import (
	"errors"
	"fmt"
	"strings"
)

func strip_comments(src string) (string, error) {
	var out strings.Builder
	n := len(src)
	line := 1
	for i := 0; i < n; {
		c := src[i]
		switch {
		case strings.HasPrefix(src[i:], "//"):
			j := strings.IndexByte(src[i:], '\n')
			if j < 0 {
				i = n
			} else {
				i += j
			}
		case strings.HasPrefix(src[i:], "/*"):
			j := strings.Index(src[i+2:], "*/")
			if j < 0 {
				return "", errors.New("unterminated comment")
			}
			line += strings.Count(src[i:i+2+j], "\n")
			out.WriteByte(' ')
			i += j + 4
		case c == '"' || c == '\'':
			j := i + 1
			for {
				if j >= n || src[j] == '\n' {
					return "", fmt.Errorf("unterminated string on line %d", line)
				}
				if src[j] == '\\' {
					j++
					if j < n && src[j] != '\n' {
						j++
					}
				} else if src[j] == c {
					break
				} else {
					j++
				}
			}
			out.WriteString(src[i : j+1])
			i = j + 1
		default:
			if c == '\n' {
				line++
			}
			out.WriteByte(c)
			i++
		}
	}
	return out.String(), nil
}
