package main

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
)

func parse_ipv4(text string) (int, error) {
	parts := strings.Split(text, ".")
	if len(parts) != 4 {
		return 0, errors.New("expected 4 parts")
	}
	total := 0
	for i, p := range parts {
		k := i + 1
		if p == "" {
			return 0, fmt.Errorf("empty part %d", k)
		}
		for _, c := range p {
			if c < '0' || c > '9' {
				return 0, fmt.Errorf("bad character in part %d", k)
			}
		}
		if len(p) > 1 && p[0] == '0' {
			return 0, fmt.Errorf("leading zero in part %d", k)
		}
		v, _ := strconv.Atoi(p)
		if len(p) > 3 || v > 255 {
			return 0, fmt.Errorf("part %d out of range", k)
		}
		total = total*256 + v
	}
	return total, nil
}
