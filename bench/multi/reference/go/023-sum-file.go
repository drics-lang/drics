package main

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
)

func isInt(s string) bool {
	d := s
	if len(d) > 0 && (d[0] == '+' || d[0] == '-') {
		d = d[1:]
	}
	if d == "" {
		return false
	}
	for _, c := range d {
		if c < '0' || c > '9' {
			return false
		}
	}
	return true
}

func sum_file(path string) (int, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return 0, errors.New("cannot read file")
	}
	total := 0
	for i, line := range strings.Split(string(data), "\n") {
		t := strings.Trim(line, " ")
		if t == "" {
			continue
		}
		if !isInt(t) {
			return 0, fmt.Errorf("line %d: not a number", i+1)
		}
		v, _ := strconv.Atoi(t)
		total += v
	}
	return total, nil
}
