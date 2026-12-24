package main

import (
	"errors"
	"fmt"
)

func parse_csv_line(line string) ([]string, error) {
	cs := []rune(line)
	n := len(cs)
	fields := []string{}
	i := 0
	for {
		if i < n && cs[i] == '"' {
			i++
			buf := []rune{}
			for {
				if i >= n {
					return nil, errors.New("unterminated quote")
				}
				if cs[i] == '"' {
					if i+1 < n && cs[i+1] == '"' {
						buf = append(buf, '"')
						i += 2
						continue
					}
					i++
					break
				}
				buf = append(buf, cs[i])
				i++
			}
			if i < n && cs[i] != ',' {
				return nil, fmt.Errorf("expected comma at %d", i)
			}
			fields = append(fields, string(buf))
		} else {
			start := i
			for i < n && cs[i] != ',' {
				if cs[i] == '"' {
					return nil, fmt.Errorf("quote in unquoted field at %d", i)
				}
				i++
			}
			fields = append(fields, string(cs[start:i]))
		}
		if i >= n {
			return fields, nil
		}
		i++
	}
}
